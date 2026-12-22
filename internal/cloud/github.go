// Package cloud replicates immutable save data to a dedicated private GitHub
// repository. Remote data is imported into the vault, never into a live game.
package cloud

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"regexp"
	"strings"
	"time"
)

const (
	base        = "savegit-v1"
	objects     = base + "/objects/"
	snapshots   = base + "/snapshots/"
	maxFile     = 100 << 20
	maxManifest = 8 << 20
)

var (
	repoName     = regexp.MustCompile(`^[A-Za-z0-9-]+/[A-Za-z0-9_.-]+$`)
	gitSHA       = regexp.MustCompile(`^[a-f0-9]{40}$`)
	objPath      = regexp.MustCompile(`^` + objects + `[a-f0-9]{64}$`)
	snapPath     = regexp.MustCompile(`^` + snapshots + `[a-f0-9]{32}\.json$`)
	errConflict  = errors.New("云端发生了变化，请重新同步。未强制覆盖任何版本")
	errMissing   = errors.New("找不到 GitHub 仓库或数据，请检查名称和令牌授权")
	errDedicated = errors.New("请使用专用的私有存档仓库，首次使用时需为空或仅含 README.md")
)

type github struct {
	baseURL, token string
	client         *http.Client
}

// No redirects, arbitrary hosts or response bodies in errors. In particular,
// the token must never reach a redirect target, URL or desktop UI error.
func (g *github) request(ctx context.Context, method, path string, data any, raw bool) (io.ReadCloser, error) {
	var payload []byte
	if data != nil {
		var err error
		payload, err = json.Marshal(data)
		if err != nil {
			return nil, err
		}
	}
	req, err := http.NewRequestWithContext(ctx, method, g.baseURL+path, bytes.NewReader(payload))
	if err != nil {
		return nil, errors.New("GitHub 请求地址无效")
	}
	req.Header.Set("Authorization", "Bearer "+g.token)
	req.Header.Set("User-Agent", "SaveGit")
	req.Header.Set("X-GitHub-Api-Version", "2022-11-28")
	req.Header.Set("Content-Type", "application/json")
	accept := "application/vnd.github+json"
	if raw {
		accept = "application/vnd.github.raw+json"
	}
	req.Header.Set("Accept", accept)
	res, err := g.client.Do(req)
	if err != nil {
		if ctx.Err() != nil {
			return nil, errors.New("同步已取消或超时")
		}
		return nil, errors.New("连接 GitHub 失败，请检查网络后重试")
	}
	if res.StatusCode >= 200 && res.StatusCode < 300 {
		return res.Body, nil
	}
	res.Body.Close()
	switch res.StatusCode {
	case 401:
		return nil, errors.New("GitHub 令牌无效或已过期")
	case 403, 429:
		return nil, errors.New("GitHub 拒绝访问，请检查令牌的 Contents 读写权限或稍后重试")
	case 404:
		return nil, errMissing
	case 409, 422:
		return nil, errConflict
	default:
		return nil, fmt.Errorf("GitHub 请求失败（HTTP %d）", res.StatusCode)
	}
}

func (g *github) api(ctx context.Context, method, path string, data, result any) error {
	r, err := g.request(ctx, method, path, data, false)
	if err != nil {
		return err
	}
	defer r.Close()
	if result == nil {
		return nil
	}
	b, err := io.ReadAll(io.LimitReader(r, 16<<20))
	if err != nil || json.Unmarshal(b, result) != nil {
		return errors.New("GitHub 响应不完整，请稍后重试")
	}
	return nil
}

type item struct {
	Mode    string `json:"mode"`
	Type    string `json:"type"`
	Path    string `json:"path"`
	SHA     string `json:"sha,omitempty"`
	Size    int64  `json:"size,omitempty"`
	Content string `json:"content,omitempty"`
}

type remote struct {
	ref, head, tree string
	files           map[string]item
}

type gitRef struct{ Object struct{ SHA string } }

// GitHub cannot create a ref via the Git data API in an entirely empty
// repository. Seed its default branch once using the Contents API.
func (g *github) inspect(ctx context.Context, uploading bool) (remote, error) {
	var info struct {
		Private, Archived, Fork bool
		Visibility              string
		Default                 string `json:"default_branch"`
	}
	r := remote{files: make(map[string]item)}
	if err := g.api(ctx, "GET", "", nil, &info); err != nil {
		return r, err
	}
	if !info.Private || (info.Visibility != "" && info.Visibility != "private") || info.Archived || info.Fork {
		return r, errDedicated
	}
	for _, part := range strings.Split(info.Default, "/") {
		if part == "" || part == "." || part == ".." || strings.ContainsAny(part, "?#%\\") {
			return r, errors.New("无法识别仓库默认分支")
		}
	}
	r.ref = "/heads/" + info.Default
	var ref gitRef
	err := g.api(ctx, "GET", "/git/ref"+r.ref, nil, &ref)
	if errors.Is(err, errConflict) || errors.Is(err, errMissing) {
		// A missing ref alone is not proof that the repository is empty.
		var branches []json.RawMessage
		if e := g.api(ctx, "GET", "/branches?per_page=1", nil, &branches); e != nil {
			return r, e
		}
		if branches == nil || len(branches) > 0 {
			return r, err
		}
		if !uploading {
			return r, nil
		}
		data := map[string]any{"message": "Initialize SaveGit vault", "content": []byte("# SaveGit\n\nPrivate game saves. Keep this repository private.\n")}
		if err = g.api(ctx, "PUT", "/contents/README.md", data, nil); err != nil {
			return r, err
		}
		err = g.api(ctx, "GET", "/git/ref"+r.ref, nil, &ref)
	}
	if err != nil {
		return r, err
	}
	r.head = ref.Object.SHA
	if !gitSHA.MatchString(r.head) {
		return r, errConflict
	}
	var commit struct{ Tree struct{ SHA string } }
	if err = g.api(ctx, "GET", "/git/commits/"+r.head, nil, &commit); err != nil {
		return r, err
	}
	r.tree = commit.Tree.SHA
	if !gitSHA.MatchString(r.tree) {
		return r, errConflict
	}
	var index struct {
		Tree      []item
		Truncated bool
	}
	if err = g.api(ctx, "GET", "/git/trees/"+r.tree+"?recursive=1", nil, &index); err != nil {
		return r, err
	}
	if index.Truncated || index.Tree == nil {
		return r, errors.New("GitHub 文件索引不完整，已停止同步")
	}
	for _, it := range index.Tree {
		if it.Type == "tree" && (it.Path == base || it.Path == base+"/objects" || it.Path == base+"/snapshots") {
			continue
		}
		if it.Mode != "100644" || it.Type != "blob" || !gitSHA.MatchString(it.SHA) || it.Size < 0 {
			return r, errDedicated
		}
		switch {
		case it.Path == "README.md":
			continue
		case objPath.MatchString(it.Path) && it.Size <= maxFile:
		case snapPath.MatchString(it.Path) && it.Size <= maxManifest:
		default:
			return r, errDedicated
		}
		r.files[it.Path] = it
	}
	return r, nil
}

// Only add files. GitHub rejects the ref update if a concurrent writer
// extended the branch after we read its head.
func (g *github) publish(ctx context.Context, r remote, items []item) error {
	if len(items) == 0 {
		return nil
	}
	var tree, commit struct{ SHA string }
	if err := g.api(ctx, "POST", "/git/trees", map[string]any{"base_tree": r.tree, "tree": items}, &tree); err != nil {
		return err
	}
	if !gitSHA.MatchString(tree.SHA) {
		return errConflict
	}
	data := map[string]any{"tree": tree.SHA, "parents": []string{r.head}, "message": "Back up SaveGit snapshots"}
	if err := g.api(ctx, "POST", "/git/commits", data, &commit); err != nil {
		return err
	}
	if !gitSHA.MatchString(commit.SHA) {
		return errConflict
	}
	var ref gitRef
	if err := g.api(ctx, "PATCH", "/git/refs"+r.ref, map[string]any{"sha": commit.SHA, "force": false}, &ref); err != nil {
		return err
	}
	if ref.Object.SHA != commit.SHA {
		return errConflict
	}
	return nil
}

func newGitHub(endpoint, repo, token string) (*github, error) {
	if !repoName.MatchString(repo) || strings.HasSuffix(repo, "/.") || strings.HasSuffix(repo, "/..") {
		return nil, errors.New("仓库名称应为 用户名/仓库名")
	}
	if strings.TrimSpace(token) == "" {
		return nil, errors.New("请填写 GitHub 令牌")
	}
	client := &http.Client{Timeout: 3 * time.Minute, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	return &github{endpoint + "/repos/" + repo, strings.TrimSpace(token), client}, nil
}
