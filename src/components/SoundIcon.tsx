import { Clapperboard, Coins, Drum, Hand, Laugh, Megaphone, Meh, Moon, Music, Trophy, X, type LucideIcon } from "lucide-react";
import type { CSSProperties } from "react";

const ICONS: Record<string, LucideIcon> = {
  hand: Hand,
  laugh: Laugh,
  megaphone: Megaphone,
  clapperboard: Clapperboard,
  trophy: Trophy,
  x: X,
  meh: Meh,
  drum: Drum,
  moon: Moon,
  coins: Coins,
  music: Music,
};

const COLORS: Record<string, string> = {
  blurple: "var(--accent-text)",
  green: "var(--green)",
  yellow: "var(--yellow)",
  red: "var(--red)",
  blue: "var(--blue)",
};

export function SoundIcon({ icon, color, size = 36 }: { icon: string; color: string; size?: number }) {
  const Icon = ICONS[icon] ?? Music;
  const c = COLORS[color] ?? COLORS.blurple;
  return (
    <span className="sound-icon" style={{ "--c": c, width: size, height: size } as CSSProperties}>
      <Icon size={size * 0.55} strokeWidth={2} />
    </span>
  );
}
