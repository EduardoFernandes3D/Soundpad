import type { LucideIcon } from "lucide-react";

export function PlaceholderPage({ icon: Icon, title, text }: { icon: LucideIcon; title: string; text: string }) {
  return (
    <div className="placeholder">
      <Icon size={36} color="var(--text-4)" />
      <h2>{title}</h2>
      <span>{text}</span>
    </div>
  );
}
