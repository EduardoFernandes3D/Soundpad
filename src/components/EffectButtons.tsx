import { AudioLines, Bot, Radio, Sparkles, TrendingUp, type LucideIcon } from "lucide-react";
import type { VoiceEffect } from "../lib/types";
import { EFFECTS } from "../lib/voice";

const ICONS: Record<VoiceEffect, LucideIcon> = {
  autotune: Sparkles,
  robot: Bot,
  deep: AudioLines,
  high: TrendingUp,
  echo: Radio,
};

const HINTS: Record<VoiceEffect, string> = {
  autotune: "Corrige a afinação para as notas do tom",
  robot: "Voz de robô numa nota só",
  deep: "Cinco semitons mais grave",
  high: "Cinco semitons mais aguda",
  echo: "Eco curto, como num salão",
};

interface Props {
  effect: VoiceEffect;
  enabled: boolean;
  onPick(effect: VoiceEffect): void;
}

/** The five effect buttons. Picking one also turns voice processing on. */
export function EffectButtons({ effect, enabled, onPick }: Props) {
  return (
    <div className="effects" role="radiogroup" aria-label="Efeito de voz">
      {EFFECTS.map((e) => {
        const Icon = ICONS[e.effect];
        const selected = e.effect === effect;
        return (
          <button
            key={e.effect}
            role="radio"
            aria-checked={selected}
            className={selected ? (enabled ? "effect on" : "effect picked") : "effect"}
            title={HINTS[e.effect]}
            onClick={() => onPick(e.effect)}
          >
            <Icon size={18} strokeWidth={2} />
            <span>{e.label}</span>
          </button>
        );
      })}
    </div>
  );
}
