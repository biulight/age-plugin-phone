import { memo, useId } from "react";

export function Mark({ size = 34 }: { size?: number }) {
  const id = useId();
  return (
    <svg
      aria-hidden="true"
      width={size * 0.74}
      height={size}
      viewBox="41 0 301 410"
      className="mark"
    >
      <KeyRibbon id={id} />
    </svg>
  );
}

export function KeyRibbon({ id, monochrome = false }: { id: string; monochrome?: boolean }) {
  return (
    <>
      {!monochrome && <defs>
        <linearGradient id={id + "s"} x1=".1" x2=".9" y1="1" y2="0">
          <stop stopColor="#06b5ad" />
          <stop offset=".45" stopColor="#19d5cb" />
          <stop offset="1" stopColor="#85e9ff" />
        </linearGradient>
        <linearGradient id={id + "t"} x1=".45" y1=".25" x2=".2" y2=".97">
          <stop stopColor="#04716e" />
          <stop offset=".32" stopColor="#009795" />
          <stop offset=".69" stopColor="#21d5cc" />
          <stop offset="1" stopColor="#00aaa6" />
        </linearGradient>
        <linearGradient id={id + "u"} x1=".25" y1=".2" x2=".71" y2=".95">
          <stop stopColor="#03666b" />
          <stop offset=".6" stopColor="#009b95" />
          <stop offset="1" stopColor="#007073" />
        </linearGradient>
      </defs>}
      <path
        fill={monochrome ? "#fff" : "url(#" + id + "t)"}
        d="M130 285L202 239 V325 H251 V370 H202 V403 H130Z"
      />
      <path
        fill={monochrome ? "#fff" : "url(#" + id + "u)"}
        d="M70 198C37 168 48 128 97 92C74 151 126 164 186 197L136 235Q89 218 70 198Z"
      />
      <path
        fill={monochrome ? "#fff" : "url(#" + id + "s)"}
        fillRule="evenodd"
        d="M66 194C4 110 104 8 229 5C299 3 340 43 338 105C336 166 282 214 205 257C147 289 133 305 130 340L130 286C130 244 147 225 188 198C242 163 284 142 284 100C284 67 255 57 222 61C148 68 36 124 66 194Z"
      />
    </>
  );
}

export function Aurora() {
  const id = useId();
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 420 200"
      preserveAspectRatio="none"
      className="aurora"
    >
      <defs>
        <linearGradient id={id}>
          <stop stopColor="#19ddbd" />
          <stop offset=".47" stopColor="#2cdad1" />
          <stop offset=".78" stopColor="#49f8ff" />
          <stop offset="1" stopColor="#60b1f4" />
        </linearGradient>
      </defs>
      {[0, 1].map((k) => (
        <g key={k} fill="none" stroke={"url(#" + id + ")"}>
          {Array.from({ length: 52 }, (_, i) => {
            const n = i / 51,
              a = k === 1;
            return (
              <path
                key={i}
                d={
                  a
                    ? "M-8 " +
                      (131 - 49 * n) +
                      " C 88 " +
                      (159 - 148 * n) +
                      " 157 " +
                      (17 + 120 * n) +
                      " 236 " +
                      (96 + 14 * n) +
                      " S 365 " +
                      (178 - 119 * n) +
                      " 428 " +
                      (50 + 32 * n)
                    : "M -8 " +
                      (46 + 76 * n) +
                      " C 82 " +
                      (49 + 34 * n) +
                      " 130 " +
                      (174 - 145 * n) +
                      " 226 " +
                      (105 + 13 * n) +
                      " S 354 " +
                      (4 + 148 * n) +
                      " 428 " +
                      (11 + 106 * n)
                }
                strokeWidth={i % 9 === 0 ? 1 : 0.66}
                opacity={
                  (a ? 0.11 : 0.16) + 0.29 * Math.pow(Math.cos(n * 3.14159), 8)
                }
              />
            );
          })}
        </g>
      ))}
    </svg>
  );
}

export const AuroraKey = memo(function AuroraKey() {
  return (
    <div className="art large">
      <Aurora />
      <Mark size={182} />
    </div>
  );
});
