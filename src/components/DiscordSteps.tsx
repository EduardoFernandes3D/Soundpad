/** How to point Discord at the virtual cable (Settings and the first-run guide). */
export function DiscordSteps() {
  return (
    <ol className="steps">
      <li>
        No Discord, abra <b>Configurações › Voz e vídeo</b>.
      </li>
      <li>
        Em <b>Dispositivo de entrada</b>, escolha <b>CABLE Output (VB-Audio Virtual Cable)</b>.
      </li>
      <li>
        Em <b>Detecção de voz</b>, desligue <b>Determinar automaticamente a sensibilidade</b> e deixe a barra bem
        baixa, para sons baixos e finais de som não serem cortados.
      </li>
      <li>
        Em <b>Supressão de ruído</b>, escolha <b>Nenhuma</b>. O Krisp corta efeitos sonoros e notas cantadas.
      </li>
      <li>Fale normalmente: a barra "Indo para o Discord" do SoundPad e a bolinha do Discord devem mexer juntas.</li>
    </ol>
  );
}
