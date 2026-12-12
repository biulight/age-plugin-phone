import { t } from "./i18n";
import { ChevronLeft, ChevronRight, type LucideIcon } from "lucide-react";
import { Aurora, Mark } from "./AuroraKey";
import type { ReactNode } from "react";

interface RowProps {
  icon: LucideIcon;
  title: ReactNode;
  desc?: ReactNode;
  value?: ReactNode;
  action?: () => void;
  disabled?: boolean;
  checked?: boolean;
}

export function Row({ icon: Icon, title, desc, value, action, disabled, checked }: RowProps) {
  const content = <>
    <Icon className="rowicon" />
    <span className="rowtext"><span>{title}</span>{desc && <small>{desc}</small>}</span>
    {value != null && <span className="value">{value}</span>}
  </>;
  if (!action) return <div className="row">{content}</div>;
  return <button className="row" onClick={action} disabled={disabled}
    role={checked === undefined ? undefined : "switch"} aria-checked={checked}>
    {content}
    {checked === undefined ? <ChevronRight className="chev" /> : <span className={checked ? "switch on" : "switch"} />}
  </button>;
}

export function Fingerprint({ value }: { value: string }) {
  return <code className="fingerprint" dir="ltr">{value.match(/.{1,16}/g)?.join(" ")}</code>;
}

export function Heading({ title, back }: { title: string; back?: () => void }) {
  return <header className="subhead">
    {back && <button className="icon" aria-label={t("back")} onClick={back}><ChevronLeft /></button>}
    <h1>{title}</h1>
  </header>;
}

export function Art({ icon: Icon }: { icon?: LucideIcon }) {
  return <div className="art"><Aurora />{Icon ? <Icon className="articon" /> : <Mark size={124} />}</div>;
}
