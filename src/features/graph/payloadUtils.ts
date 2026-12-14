// Helpers for the step payload viewer (screenshots / large tool dumps).
//
// `ToolOutput.full_data` is stored in an in-memory payload store and was never
// surfaced: the screenshot/DOM payloads of a run existed but no UI fetched
// them. These pure helpers turn an arbitrary payload into something the
// inspector can render safely (image data URL or truncated pretty JSON).

const IMAGE_KEYS = [
  'base64_png',
  'image_base64',
  'screenshot_base64',
  'png_base64',
  'base64',
  'image',
  'screenshot',
  'png',
];
const MIME_KEYS = ['mime', 'mime_type', 'media_type'];

function asDataUrl(base64: string, mime: string): string | null {
  const trimmed = base64.trim();
  if (!trimmed) return null;
  if (trimmed.startsWith('data:')) return trimmed;
  // Guard against dumping kilobyte-sized non-base64 text into an <img>.
  if (!/^[A-Za-z0-9+/=\r\n]+$/.test(trimmed)) return null;
  return `data:${mime};base64,${trimmed.replace(/\s+/g, '')}`;
}

/** Extract a renderable image data URL from a tool payload, if it is one. */
export function extractImageDataUrl(payload: unknown): string | null {
  if (typeof payload === 'string') {
    // A bare string is ambiguous (could be any text); only a data URL is
    // unambiguously an image.
    const trimmed = payload.trim();
    return trimmed.startsWith('data:image/') ? trimmed : null;
  }
  if (!payload || typeof payload !== 'object') return null;
  const record = payload as Record<string, unknown>;

  let mime = 'image/png';
  for (const key of MIME_KEYS) {
    const value = record[key];
    if (typeof value === 'string' && value.startsWith('image/')) {
      mime = value;
      break;
    }
  }

  for (const key of IMAGE_KEYS) {
    const value = record[key];
    if (typeof value === 'string') {
      const url = asDataUrl(value, mime);
      if (url) return url;
    }
  }
  return null;
}

/** Pretty-print a payload for the inspector, bounded so huge dumps stay usable. */
export function formatPayloadPreview(payload: unknown, maxChars = 4000): string {
  let text: string;
  if (typeof payload === 'string') {
    text = payload;
  } else {
    try {
      // JSON.stringify(undefined) returns undefined (not a string).
      text = JSON.stringify(payload, null, 2) ?? String(payload);
    } catch {
      text = String(payload);
    }
  }
  if (text.length <= maxChars) return text;
  return `${text.slice(0, maxChars)}\n… truncated ${text.length - maxChars} chars`;
}

/** Short human description of a payload for the collapsed state. */
export function describePayload(payload: unknown): string {
  if (payload == null) return 'no payload';
  if (extractImageDataUrl(payload)) return 'image';
  if (Array.isArray(payload)) return `${payload.length} items`;
  if (typeof payload === 'object') {
    const keys = Object.keys(payload as Record<string, unknown>);
    return keys.length ? `object (${keys.slice(0, 4).join(', ')}${keys.length > 4 ? '…' : ''})` : 'empty object';
  }
  return typeof payload;
}
