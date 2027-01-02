import { useId } from "react";

export function Logo({ size = 30 }: { size?: number }) {
  const clipId = `logo-tri-${useId().replace(/:/g, "")}`;
  return (
    <svg
      className="logo"
      width={size}
      height={size}
      viewBox="0 0 512 512"
      fill="none"
      aria-hidden="true"
    >
      <rect
        x="16"
        y="16"
        width="480"
        height="480"
        rx="108"
        fill="var(--logo-bg, #F4F6FA)"
        stroke="var(--logo-edge, #D8DEE9)"
        strokeWidth="6"
      />
      <defs>
        <clipPath id={clipId}>
          <path d="M712.1 408.3L1376.4 793.6A32.0 32.0 0 0 1 1376.3 849.0L712.0 1234.1A32.0 32.0 0 0 1 664.0 1206.4L664.0 436.0A32.0 32.0 0 0 1 712.1 408.3Z" />
        </clipPath>
      </defs>
      <g transform="translate(-106.823 -51.395) scale(0.37434)">
        <g clipPath={`url(#${clipId})`}>
          <rect
            x="624"
            y="340"
            width="880"
            height="962"
            fill="var(--logo-primary, #2563EB)"
          />
          <polygon
            points="1171.5,200.0 1900.0,200.0 1900.0,1500.0 748.0,1500.0"
            fill="var(--logo-accent, #EA7A2E)"
          />
        </g>
        <path
          d="M1129,791L1130,801L1136,813L1145,821L1161,826L1182,820L1192,809L1196,793L1195,782L1188,769L1181,763L1167,758L1154,759L1142,765L1134,774ZM868,835L868,831L879,823L909,821L934,811L944,804L962,783L1010,763L1069,746L1082,750L1087,743L1099,748L1106,740L1111,741L1114,745L1118,745L1123,738L1136,742L1141,735L1158,735L1222,769L1221,775L1212,788L1209,810L1200,825L1180,839L1159,842L1135,834L1120,821L1100,819L1088,824L1076,837L1054,833L1037,836L1030,840L1016,856L998,853L982,856L969,866L963,878L962,898L965,917L952,923L945,923L928,904L904,888L897,886L877,888L870,883L869,876L876,865L876,850ZM743,1083L744,1034L755,986L777,938L812,890L842,861L864,846L868,857L860,876L864,890L873,896L896,895L908,901L926,914L930,921L876,946L841,972L820,993L800,1018L781,1048L763,1088L752,1126L748,1119Z"
          fill="var(--logo-mark, #FFFFFF)"
          fillRule="evenodd"
        />
      </g>
    </svg>
  );
}
