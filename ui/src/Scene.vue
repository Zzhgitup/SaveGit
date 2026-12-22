<script setup>
import { computed, useId } from "vue";
const props = defineProps({
  kind: { type: Number, default: 0 },
  wide: Boolean,
});
const id = "v" + useId();
const url = (k) => "url(#" + id + k + ")";
const colors = [
  [
    "#4658aa",
    "#e292b6",
    "#ffc590",
    "#a46b9c",
    "#674c89",
    "#403b78",
    "#222855",
    "#121936",
  ],
  [
    "#197587",
    "#8bcbb5",
    "#ffe3a4",
    "#79b2a4",
    "#398d8b",
    "#146367",
    "#104554",
    "#0e2c39",
  ],
  [
    "#141440",
    "#545ec9",
    "#fc91d7",
    "#8f66c4",
    "#4447a2",
    "#262f74",
    "#171644",
    "#0d0e2a",
  ],
  [
    "#d95351",
    "#ff995b",
    "#fff1a7",
    "#f09c62",
    "#d87143",
    "#a33f3e",
    "#632b3b",
    "#321c30",
  ],
  [
    "#185285",
    "#73c3ec",
    "#fcebd3",
    "#83b1cc",
    "#537fb0",
    "#385789",
    "#263760",
    "#151d39",
  ],
  [
    "#231440",
    "#795cad",
    "#edb7be",
    "#c177af",
    "#6e539e",
    "#392e74",
    "#241f53",
    "#14102f",
  ],
];
const c = computed(() => colors[props.kind]);
function rand(i) {
  const a = Math.sin(i * 5.435 + 3.9) * 44325.554;
  return a - Math.floor(a);
}
const forest = computed(() => {
  const result = [];
  for (let i = 0; i < 3; i++) {
    let d = "M -10 360";
    for (let x = -6; x < 816; x += 2) {
      const y =
        224 +
        i * 29 +
        9 * Math.sin(x / 78 + i * 1.5) +
        4 * Math.cos(x / 23 + i * 2) +
        Math.pow(x / 825, 4) * 99;
      const h = (2 + rand(x + i * 300) * 8) * (1 + i * 0.3);
      d +=
        " L" +
        x +
        " " +
        Math.floor(y) +
        "l1 -" +
        Math.ceil(h) +
        " 1 " +
        Math.ceil(h);
    }
    result.push(d + "V360Z");
  }
  return result;
});
</script>
<template>
  <svg
    viewBox="0 0 800 360"
    preserveAspectRatio="xMidYMid slice"
    aria-hidden="true"
  >
    <defs>
      <linearGradient :id="id + 's'" x2="0" y2="1">
        <stop :stop-color="c[0]" />
        <stop offset=".47" :stop-color="c[1]" />
        <stop offset=".7" :stop-color="c[2]" />
      </linearGradient>
      <radialGradient :id="id + 'g'">
        <stop stop-color="#fff8b7" stop-opacity=".78" />
        <stop offset="1" stop-color="#fff5e2" stop-opacity="0" />
      </radialGradient>
      <linearGradient :id="id + 'w'" x2="0" y2="1">
        <stop :stop-color="c[2]" />
        <stop offset="1" :stop-color="c[4]" />
      </linearGradient>
      <g :id="id + 'p'">
        <path
          d="M-2 0v-17l-19 3 11-10-8 1 11-12-8 2 10-12-7 2 8-12-5 2 7-12-4 2 6-19 6 21-4-3 8 13-6-3 10 13-9-3 12 14-10-3 12 13-8-2 11 10-19-3V0Z"
        />
      </g>
    </defs>
    <path :fill="url('s')" d="M0 0h800v360H0z" />
    <circle
      v-for="i in 93"
      :key="i"
      :cx="rand(i) * 800"
      :cy="rand(i + 9) * 140"
      :r="rand(i + 7) + 0.28"
      fill="#fff"
      :opacity="rand(i + 314) * 0.8"
    />
    <g
      :transform="
        'translate(' +
        (wide ? 562 : [500, 321, 575, 368, 480, 305][kind]) +
        ',' +
        (kind === 5 ? 114 : 135) +
        ')'
      "
    >
      <circle :fill="url('g')" r="170" />
      <circle :r="kind === 5 ? 75 : 43" fill="#fff6d4" />
      <ellipse
        v-if="kind === 5"
        rx="131"
        ry="18"
        fill="none"
        stroke="#ffe3cf"
        stroke-width="7"
        transform="rotate(-20)"
      />
    </g>
    <g fill="#fff4da" opacity=".34">
      <path
        d="M800 98q-48-2-72 5-24-12-58 4-35-2-56 7h186M23 132q53-10 99-5 22-13 67-6 16-9 78-6l78 17Z"
      />
      <path
        v-for="i in 17"
        :key="i"
        :transform="
          'translate(' +
          rand(i + 10) * 800 +
          ' ' +
          (93 + rand(i + 4) * 88) +
          ') scale(' +
          rand(i + 5) +
          ')'
        "
        d="M-65 0Q-31-2-19-1Q5-8 26-4L95 0Z"
      />
    </g>
    <path
      :fill="c[3]"
      d="M0 165l54 12 51-29 33 23 47-13 53 30 62-44 19 11 24-12 89 50 25-5 38 17 46-30 25 11 55-25 82 19 97-56v145H0Z"
    />
    <path
      :fill="c[4]"
      d="M0 148l93 28 37-13 95 37 97-9 24 7 39-21 47 13 92 37 56-27 52-21 36-27 58 35 74-24v123H0z"
    />
    <g
      v-if="kind === 4 || kind === 0 || kind === 1"
      :transform="kind === 4 ? 'translate(63 -22)' : 'translate(0 0)'"
    >
      <path
        :fill="c[4]"
        d="M125 225l92-34 48-30 26-5 57-53 30 28 9 2 31 27 31 6 73 50-43 49H125Z"
      />
      <path
        fill="#ffe5df"
        opacity=".91"
        d="M263 163l28-7 57-53 30 28 9 2 31 27-38-16 4 10-31-22-26 24 12-21-37 32 7-12Z"
      />
      <path
        :fill="c[5]"
        opacity=".36"
        d="M348 103l-9 32-54 76 74-62 39 29 30 7 45 34-140 6-37-18 45-83Z"
      />
    </g>
    <path :fill="url('w')" d="M0 226H800V360H0Z" />
    <g stroke="#ffefda" stroke-linecap="round">
      <path
        v-for="i in 75"
        :key="i"
        :opacity="rand(i + 16) * 0.7"
        :d="
          'M' +
          rand(i + 73) * 800 +
          ' ' +
          (227 + rand(i + 32) * 104) +
          'h' +
          rand(i) * 68
        "
      />
    </g>
    <path
      :fill="c[5]"
      d="M0 124l93 50 104 26 63 33 147 9-4 4H0ZM800 156l-103 32-30 25-116 27h249Z"
    />
    <path
      v-for="(d, i) in forest"
      :key="i"
      :d="d"
      :fill="c[5 + i]"
      :transform="'translate(' + i * 14 + ' 0) scale(.50 1)'"
    />
    <path
      v-for="(d, i) in forest"
      :key="i"
      :d="d"
      :fill="c[5 + i]"
      :transform="'translate(' + (822 + i * 4) + ' 0) scale(-.34 1)'"
    />
    <path :fill="c[6]" d="M800 230l-158 5-61 31-72 12 64 3 227 1Z" />
    <g
      v-if="kind === 0 || kind === 4"
      :fill="c[6]"
      transform="translate(650 230)"
    >
      <path
        d="M-32 9l9-88h5L-27 9M32 9l-9-88h-5L27 9M-39-78h78v6h-78zM-28-79v-24h56v24h-56M-38-101l38-19 38 19Z"
      />
      <path
        d="M0-117v-37m0 17 14-4m-38 70 50 48m-51 0 48-48M-38-76v-10h76v10"
        fill="none"
        :stroke="c[6]"
        stroke-width="2.4"
      />
      <path fill="#ffce83" d="M-22-98h10v12h-10zm13 0h10v12H-9zm13 0h8v12H4z" />
      <path d="M-3-155l24 4-8 3 4 4-20-3z" fill="#ff936e" />
    </g>
    <g
      v-if="kind === 3 || kind === 1"
      :fill="c[6]"
      transform="translate(193 255)"
    >
      <path
        d="M-64-109h128v8H-64zM-39 0l6-137h9L-30 0m69 0-6-137h-9l6 137M-67-147Q0-133 67-147l-7 14q-60 10-120 0Z"
      />
      <path d="M-6-135H6v29H-6Z" />
    </g>
    <g v-if="kind === 2 || kind === 5" :fill="c[6]">
      <g
        v-for="i in 23"
        :key="i"
        :transform="
          'translate(' + (100 + i * 10) + ' ' + (110 + rand(i) * 87) + ')'
        "
      >
        <path d="M0 135V0h6v-15h3V0h10v135Z" />
        <path
          d="M5 9h3m4 0h3M5 22h3M5 31h3m4 0h3"
          stroke="#ffb684"
          stroke-width="3"
        />
      </g>
    </g>
    <g :fill="c[7]">
      <path
        d="M0 205l193 57 80 45 131 53H0ZM800 236l-99 19-131 46-74 9-112 50h416Z"
      />
      <use
        v-for="i in 13"
        :key="i"
        :href="'#' + id + 'p'"
        :transform="
          'translate(' +
          i * 18 +
          ' ' +
          (238 + i * 6) +
          ') scale(' +
          (rand(i) * 1.9 + 0.4) +
          ')'
        "
      />
      <use
        v-for="i in 8"
        :key="i"
        :href="'#' + id + 'p'"
        :transform="
          'translate(' +
          (812 - i * 14) +
          ' ' +
          (263 + i * 3) +
          ') scale(' +
          (rand(i + 12) * 1.7 + 0.55) +
          ')'
        "
      />
    </g>
    <g :stroke="c[6]" stroke-width="2" stroke-linecap="round" fill="none">
      <path
        v-for="i in 5"
        :key="i"
        d="M-9-4Q-1-4 0 1Q2-5 9-6"
        :transform="
          'translate(' +
          (383 + i * 20) +
          ' ' +
          (103 - rand(i + 11) * 40) +
          ') scale(' +
          (rand(i) * 0.64 + 0.36) +
          ')'
        "
      />
    </g>
  </svg>
</template>
