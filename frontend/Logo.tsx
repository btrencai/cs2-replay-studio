import { useId } from "react";

export function Logo({ size = 30 }: { size?: number }) {
  const uid = useId().replace(/:/g, "");
  const bgId = `${uid}-logo-bg`;
  const fadeId = `${uid}-logo-fade`;
  return (
    <svg
      className="logo"
      width={size}
      height={size}
      viewBox="0 0 512 512"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient
          id={bgId}
          x1="40"
          y1="32"
          x2="472"
          y2="480"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0" stopColor="#1F4285" />
          <stop offset="0.55" stopColor="#1657BE" />
          <stop offset="1" stopColor="#0E367D" />
        </linearGradient>
        <linearGradient id={fadeId} x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0" stopColor="#38E1F5" />
          <stop offset="0.42" stopColor="#3B82F6" />
          <stop offset="0.78" stopColor="#8B5CF6" />
          <stop offset="1" stopColor="#D946EF" />
        </linearGradient>
      </defs>
      <rect
        x="20"
        y="20"
        width="472"
        height="472"
        rx="110"
        fill={`url(#${bgId})`}
      />
      <rect
        x="23"
        y="23"
        width="466"
        height="466"
        rx="107"
        fill="none"
        stroke="#93C5FD"
        strokeOpacity="0.22"
        strokeWidth="4"
      />
      <path
        d="M399.78 230.65A146 146 0 1 1 174.36 134.96"
        fill="none"
        stroke="#F8FAFC"
        strokeWidth="42"
        strokeLinecap="round"
      />
      <polygon
        points="202.55,115.95 181.19,166.54 147.63,116.80"
        fill="#F8FAFC"
        stroke="#F8FAFC"
        strokeWidth="6"
        strokeLinejoin="round"
      />
      <g stroke="#F8FAFC" strokeWidth="30" strokeLinecap="round">
        <line x1="256" y1="55" x2="256" y2="79" />
        <line x1="256" y1="433" x2="256" y2="457" />
        <line x1="55" y1="256" x2="79" y2="256" />
        <line x1="433" y1="256" x2="457" y2="256" />
      </g>
      <g transform="translate(256 256) rotate(45)">
        <rect
          x="-72"
          y="-72"
          width="144"
          height="144"
          rx="26"
          fill={`url(#${fadeId})`}
        />
        <path
          d="M-72 28.8H72V48Q72 72 48 72H-48Q-72 72-72 48Z"
          fill="#FBBF24"
        />
        <rect
          x="-72"
          y="-72"
          width="144"
          height="144"
          rx="26"
          fill="none"
          stroke="#F8FAFC"
          strokeWidth="8"
        />
        <line
          x1="-72"
          y1="28.8"
          x2="72"
          y2="28.8"
          stroke="#F8FAFC"
          strokeWidth="7"
        />
      </g>
    </svg>
  );
}
