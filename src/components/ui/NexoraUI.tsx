import React, { memo } from "react";

export const NxCard = memo(function NxCard({
  title,
  subtitle,
  badge,
  interactive = false,
  className = "",
  children,
  ...rest
}: React.HTMLAttributes<HTMLDivElement> & {
  title?: string;
  subtitle?: string;
  badge?: React.ReactNode;
  interactive?: boolean;
}) {
  return (
    <div
      className={`nx-card${interactive ? " nx-card-interactive" : ""}${
        className ? ` ${className}` : ""
      }`}
      {...rest}
    >
      {(title || badge) && (
        <div className="nx-card-header">
          <div>
            {title && <div className="nx-card-title">{title}</div>}
            {subtitle && <div className="nx-card-subtitle">{subtitle}</div>}
          </div>
          {badge}
        </div>
      )}
      {children}
    </div>
  );
});

export const NxButton = memo(function NxButton({
  variant = "secondary",
  className = "",
  type = "button",
  children,
  ...rest
}: React.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "primary" | "secondary" | "ghost";
}) {
  const variantClass =
    variant === "primary"
      ? " nx-btn-primary"
      : variant === "ghost"
        ? " nx-btn-ghost"
        : "";
  return (
    <button
      type={type}
      className={`nx-btn${variantClass}${className ? ` ${className}` : ""}`}
      {...rest}
    >
      {children}
    </button>
  );
});

export const NxSwitch = memo(function NxSwitch({
  checked,
  onChange,
  disabled = false,
  ariaLabel,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  ariaLabel: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      className="nx-switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
    >
      <span className="nx-switch-thumb" aria-hidden="true" />
    </button>
  );
});

export const NxBadge = memo(function NxBadge({
  tone = "neutral",
  className = "",
  children,
}: {
  tone?: "neutral" | "accent" | "success" | "warning";
  className?: string;
  children: React.ReactNode;
}) {
  const toneClass = tone === "neutral" ? "" : ` nx-badge-${tone}`;
  return (
    <span className={`nx-badge${toneClass}${className ? ` ${className}` : ""}`}>
      {children}
    </span>
  );
});

export const NxMeter = memo(function NxMeter({
  value,
  color = "var(--nx-accent-primary)",
  label,
  valueText,
}: {
  value: number;
  color?: string;
  label?: string;
  valueText?: string;
}) {
  const pct = Math.max(0, Math.min(100, Number.isFinite(value) ? value : 0));
  return (
    <div className="nx-meter">
      {label && (
        <span style={{ fontSize: "11px", color: "var(--island-subtext)", minWidth: 30 }}>
          {label}
        </span>
      )}
      <div className="nx-meter-track">
        <div
          className="nx-meter-fill"
          style={{ width: `${pct}%`, background: color }}
        />
      </div>
      {valueText && (
        <span
          style={{
            fontSize: "11px",
            fontFamily: "var(--nx-font-mono)",
            color: "var(--island-text)",
            minWidth: 32,
            textAlign: "end",
          }}
        >
          {valueText}
        </span>
      )}
    </div>
  );
});

export const NxSectionHeader = memo(function NxSectionHeader({
  eyebrow,
  title,
  description,
  actions,
}: {
  eyebrow?: string;
  title: string;
  description?: string;
  actions?: React.ReactNode;
}) {
  return (
    <div className="nx-section-header">
      <div>
        {eyebrow && <div className="nx-section-eyebrow">{eyebrow}</div>}
        <h2 className="settings-section-title" style={{ marginBottom: 4 }}>
          {title}
        </h2>
        {description && (
          <p className="settings-section-desc" style={{ marginBottom: 0 }}>
            {description}
          </p>
        )}
      </div>
      {actions}
    </div>
  );
});
