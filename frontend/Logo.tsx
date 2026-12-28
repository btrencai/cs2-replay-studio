export function Logo({ size = 30 }: { size?: number }) {
  return (
    <svg
      className="logo"
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient
          id="yc-logo-g"
          x1="4"
          y1="2"
          x2="28"
          y2="30"
          gradientUnits="userSpaceOnUse"
        >
          <stop stopColor="#45A8FF" />
          <stop offset="1" stopColor="#1261E6" />
        </linearGradient>
      </defs>
      <rect x="1" y="1" width="30" height="30" rx="9" fill="url(#yc-logo-g)" />
      <path d="M11.5 8.5 23.8 16 11.5 23.5V8.5Z" fill="#fff" />
      <circle cx="24.5" cy="7.5" r="2.4" fill="#FFD25D" />
      <circle cx="27" cy="12.8" r="1.3" fill="#5EE0FF" />
    </svg>
  );
}
