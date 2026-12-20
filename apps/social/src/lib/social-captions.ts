export type SocialCaption = {lang: string; url: string}
export type SocialCaptionCue = {start: number; end: number; text: string}

// Lê os horários e o texto dos blocos WebVTT para o player nativo.
export function parseSocialCaptions(vtt: string): SocialCaptionCue[] {
  const seconds = (value: string) => {
    const parts = value.split(':').map(Number)
    return parts.reduce((total, part) => total * 60 + part, 0)
  }
  const cues: SocialCaptionCue[] = []
  for (const block of vtt.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').split(/\n\s*\n/)) {
    const lines = block.split('\n')
    const index = lines.findIndex(line => line.includes(' --> '))
    if (index < 0) continue
    const match = lines[index].match(/^((?:\d{2,}:)?\d{2}:\d{2}\.\d{3})\s+-->\s+((?:\d{2,}:)?\d{2}:\d{2}\.\d{3})/)
    if (!match) continue
    const start = seconds(match[1])
    const end = seconds(match[2])
    const text = lines.slice(index + 1).join('\n').replace(/<[^>]*>/g, '').trim()
    if (end > start && text) cues.push({start, end, text})
  }
  return cues
}
