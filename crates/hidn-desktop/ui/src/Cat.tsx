import { useEffect, useRef } from 'react'

export function Logo() {
  return (
    <svg className="logo" role="img" aria-label="Hidn" viewBox="0 0 128 41" fill="currentColor">
      <path d="M1 1H10Q11 1 11 2V15Q14 11 19 11Q29 11 29 22V39H19V24Q19 19.5 15 19.5Q11 19.5 11 25V39H1Q0 39 0 38V2Q0 1 1 1Z" />
      <path d="M34 12H44V39H34Z" />
      <ellipse cx="39" cy="4.8" rx="5.6" ry="4.8" />
      <path
        fillRule="evenodd"
        d="M68 1H78V39H68V36Q65 40 60 40C44 40 44 11 60 11Q65 11 68 15Z M63 19C56 19 56 31.5 63 31.5C70 31.5 70 19 63 19Z"
      />
      <path d="M83 12H92.5V15Q96 11 101 11Q111 11 111 22V39H101V24Q101 19.5 97 19.5Q93 19.5 93 25V39H83Z" />
      <circle cx="121.5" cy="34" r="5.7" fill="#b7551c" />
    </svg>
  )
}

export function Cat({ sleep = false }: { sleep?: boolean }) {
  const pupils = useRef<SVGGElement>(null)
  useEffect(() => {
    if (sleep || matchMedia('(prefers-reduced-motion: reduce)').matches) return
    const follow = (e: PointerEvent) => {
      const area = pupils.current?.ownerSVGElement?.getBoundingClientRect()
      if (!area) return
      const x = e.clientX - area.left - area.width * 0.45
      const y = e.clientY - area.top - area.height * 0.6
      const scale = 8 / Math.max(70, Math.hypot(x, y))
      pupils.current?.setAttribute('transform', 'translate(' + x * scale + ' ' + y * scale + ')')
    }
    window.addEventListener('pointermove', follow)
    return () => window.removeEventListener('pointermove', follow)
  }, [sleep])
  return (
    <svg
      viewBox="0 0 304 147"
      className={'cat' + (sleep ? ' asleep' : '')}
      aria-hidden="true"
      fill="#140f0b"
    >
      <ellipse cx="149" cy="127" rx="126" ry="9" fill="#eac9a3" />
      {sleep ? (
        <>
          <path
            d="M218 114Q295 102 262 66"
            fill="none"
            stroke="#140f0b"
            strokeWidth="23"
            strokeLinecap="round"
          />
          <path d="M31 124C24 53 130 27 180 84Q219 92 224 124Z" />
          <path d="M128 107L135 47Q137 39 145 43L171 61Q191 56 205 61L235 46Q242 43 242 52L243 107Q244 130 218 130H150Q126 130 128 107Z" />
          <path
            d="M151 94q9 12 20 0m31 0q10 12 20 0"
            stroke="#ffd18d"
            fill="none"
            strokeWidth="4"
            strokeLinecap="round"
          />
          <path d="M182 103h8l-4 4Z" fill="#ffd18d" />
          <path d="M33 118Q12 117 21 128Q29 135 89 128M131 120Q110 126 123 133L169 131L161 117" />
          <path
            d="M124 124Q120 113 149 113M137 123l-3 8m13-9-2 8"
            stroke="#fff0d8"
            strokeWidth="2.4"
            fill="none"
            strokeLinecap="round"
          />
          <g
            className="dream"
            fill="none"
            stroke="#954518"
            strokeWidth="4"
            strokeLinecap="round"
            strokeLinejoin="round"
            transform="translate(-16 -10)"
          >
            <path d="M72 52l12-3-9 16 13-3M44 21l17-4-13 22 17-4" />
          </g>
        </>
      ) : (
        <>
          <path
            className="tail"
            d="M188 113C269 153 240 51 276 59"
            stroke="#140f0b"
            strokeWidth="23"
            fill="none"
            strokeLinecap="round"
          />
          <path d="M44 124Q43 95 62 70Q66 37 74 16Q77 9 84 15L114 42Q137 37 160 42L194 16Q201 12 202 20L211 71Q232 93 229 125Z" />
          <g className="eyes" fill="#ffd18d">
            <ellipse cx="102" cy="84" rx="21" ry="20" transform="rotate(18 102 84)" />
            <ellipse cx="171" cy="84" rx="21" ry="20" transform="rotate(-18 171 84)" />
            <g ref={pupils} fill="#140f0b">
              <ellipse cx="106" cy="86" rx="7.6" ry="10" />
              <ellipse cx="167" cy="86" rx="7.6" ry="10" />
            </g>
          </g>
          <path
            d="M18 45l16 9M12 69l17 2M233 36l10-15m4 28 17-7"
            fill="none"
            stroke="#a2511c"
            strokeLinecap="round"
            strokeWidth="4.5"
          />
          {[42, 178].map((x) => (
            <g key={x} transform={'translate(' + x + ' 102)'}>
              <path d="M0 19C0 7 11 0 24 0Q49 0 49 21Q50 34 35 31Q25 37 15 32Q0 36 0 19Z" />
              <path
                d="M13 21l2 11M32 20l3 11M2 12Q8-2 27 0"
                stroke="#fff0d8"
                strokeWidth="2.2"
                strokeLinecap="round"
                fill="none"
              />
            </g>
          ))}
        </>
      )}
    </svg>
  )
}
