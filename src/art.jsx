export function Logo() {
  return (
    <svg width="30" height="30" viewBox="0 0 36 36" fill="none" aria-hidden="true">
      <path fill="#9e8efa" d="M2 12.6 30.7 3 15.5 20Z" />
      <path fill="#6653dd" d="m2 12.6 13.5 7.3L30.7 3 20 26.3Z" />
      <path fill="#b1a6fd" d="m7.5 19.3 9 4.4L30.7 3l-6.6 29.6Z" />
      <path fill="#7c69ed" d="M7.5 19.3 24 32.6l-12.9-3.3Z" />
    </svg>
  )
}
export function Plane() {
  return (
    <svg className="plane" viewBox="0 0 206 118" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="wing" x1="69" y1="43" x2="146" y2="76" gradientUnits="userSpaceOnUse">
          <stop stopColor="#DAD4FF" />
          <stop offset="1" stopColor="#A395F9" />
        </linearGradient>
        <linearGradient id="fold" x1="128" y1="36" x2="142" y2="83" gradientUnits="userSpaceOnUse">
          <stop stopColor="#B8ADFF" />
          <stop offset="1" stopColor="#8169F0" />
        </linearGradient>
        <linearGradient id="edge" x1="151" y1="20" x2="98" y2="79" gradientUnits="userSpaceOnUse">
          <stop stopColor="#A293FF" />
          <stop offset="1" stopColor="#6045D2" />
        </linearGradient>
      </defs>
      <path
        d="M9 87q25 18 49 1c19-14-3-30-11-17-10 17 22 33 45 10"
        stroke="#A396EC"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeDasharray="3.4 5"
      />
      <path d="M66 47 158 16 95 65Z" fill="url(#wing)" />
      <path d="m95 65 63-49-54 57-5 15Z" fill="url(#edge)" />
      <path d="m99 88 6-23 16 8Z" fill="#AC9CFF" />
      <path d="m105 65 53-49-22 69Z" fill="url(#fold)" />
      <path d="M68 47 158 16l-53 49" stroke="#fff" strokeWidth="1.1" strokeLinejoin="round" opacity=".68" />
      <path d="M54 20q1.5 9.5 10 10-8.5 1-10 10-1-9-10-10 9-1 10-10Z" fill="#AF9BFF" />
      <path d="M171 61q1.5 7.5 8 8-6.5 1-8 8-1-7-8-8 7-1 8-8Z" fill="#AF9BFF" />
      <path d="M32 45q1 5 5 5-4 .7-5 5-.7-4.3-5-5 4.3 0 5-5Z" fill="#D9CEFF" />
      <circle cx="179" cy="40" r="2.3" fill="#D5CBFC" />
      <circle cx="81" cy="16" r="1.7" fill="#D5CBFC" />
      <circle cx="151" cy="93" r="2" fill="#DBD0FC" />
    </svg>
  )
}
export function Codex() {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
      width="17"
      height="17"
      strokeWidth="1.7"
      aria-hidden="true"
    >
      <path d="M6 19a5 5 0 0 1-1.5-9.7A7 7 0 0 1 18 8a5.6 5.6 0 0 1 .1 11Z" />
      <path d="m8 10 3 3-3 3m5 0h3" />
    </svg>
  )
}
