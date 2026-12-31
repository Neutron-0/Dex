// Capture, Still Image Editor, OCR, Screen Recording & Annotate View (M3)
// Screen recording and screenshot history are strictly OFF by default.

import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  Camera,
  Eraser,
  Film,
  PenTool,
  Save,
  ScanText,
  Square,
  Trash2,
} from 'lucide-react';
import { safeInvoke } from '../../services/tauriBridge';
import {
  Badge,
  Button,
  EmptyState,
  ErrorBanner,
  Input,
  SectionHeading,
  Switch,
} from '../../components/ui';

interface ScreenshotHistoryItem {
  id: string;
  path: string;
  mode: string;
  width: number;
  height: number;
  created_at_ms: number;
  ocr_text?: string | null;
}

interface RecordingStatus {
  recording: boolean;
  kind?: string | null;
  session_id?: string | null;
  started_at_ms?: number | null;
  output_path?: string | null;
}

type EditorTool = 'pen' | 'box' | 'redact' | 'text';

export const CaptureView: React.FC = () => {
  const [historyEnabled, setHistoryEnabled] = useState(false);
  const [items, setItems] = useState<ScreenshotHistoryItem[]>([]);
  const [recording, setRecording] = useState<RecordingStatus>({ recording: false });
  const [consentChecked, setConsentChecked] = useState(false);
  const [ocrPath, setOcrPath] = useState('');
  const [ocrResult, setOcrResult] = useState<string | null>(null);
  const [annotationText, setAnnotationText] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [editorTool, setEditorTool] = useState<EditorTool>('pen');
  const [drawing, setDrawing] = useState(false);
  const startRef = useRef<{ x: number; y: number } | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  const loadState = useCallback(async () => {
    try {
      const [hist, rec] = await Promise.all([
        safeInvoke<{ enabled: boolean; items: ScreenshotHistoryItem[] }>('get_screenshot_history'),
        safeInvoke<RecordingStatus>('get_screen_recording_status'),
      ]);
      setHistoryEnabled(Boolean(hist?.enabled));
      setItems(Array.isArray(hist?.items) ? hist.items : []);
      setRecording(rec ?? { recording: false });
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    void loadState();
  }, [loadState]);

  const handleCapture = async (mode: 'fullscreen' | 'window' | 'area') => {
    setError(null);
    setNotice(null);
    try {
      const item = await safeInvoke<ScreenshotHistoryItem>('capture_screenshot', { mode });
      setNotice(`Captured ${mode} screenshot (${item.width}x${item.height}).`);
      if (item.path) setOcrPath(item.path);
      await loadState();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleToggleHistory = async (enabled: boolean) => {
    setError(null);
    try {
      await safeInvoke('set_screenshot_history_enabled', { enabled });
      setHistoryEnabled(enabled);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleStartRecording = async (kind: 'screen' | 'annotate') => {
    setError(null);
    setNotice(null);
    try {
      const st = await safeInvoke<RecordingStatus>('start_screen_recording', {
        kind,
        consentConfirmed: consentChecked,
      });
      setRecording(st);
      setNotice(`Started ${kind} recording session.`);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleStopRecording = async () => {
    setError(null);
    try {
      const st = await safeInvoke<RecordingStatus>('stop_screen_recording');
      setRecording(st);
      setNotice(`Stopped recording. Output: ${st.output_path ?? 'saved locally'}.`);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleOcr = async () => {
    if (!ocrPath.trim()) {
      setError('Enter a screenshot file path to run OCR.');
      return;
    }
    setError(null);
    try {
      const text = await safeInvoke<string>('ocr_screen_region', { path: ocrPath.trim() });
      setOcrResult(text);
    } catch (e) {
      setError(String(e));
    }
  };

  const getCoords = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    return {
      x: ((e.clientX - rect.left) / rect.width) * e.currentTarget.width,
      y: ((e.clientY - rect.top) / rect.height) * e.currentTarget.height,
    };
  };

  const onCanvasDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const ctx = canvasRef.current?.getContext('2d');
    if (!ctx) return;
    const pt = getCoords(e);
    startRef.current = pt;
    setDrawing(true);
    if (editorTool === 'pen') {
      ctx.strokeStyle = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.moveTo(pt.x, pt.y);
    } else if (editorTool === 'text') {
      const label = annotationText.trim() || 'Note';
      ctx.fillStyle = getComputedStyle(document.documentElement).getPropertyValue('--state-approval').trim();
      ctx.font = 'bold 16px sans-serif';
      ctx.fillText(label, pt.x, pt.y);
      setDrawing(false);
    }
  };

  const onCanvasMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!drawing || editorTool !== 'pen') return;
    const ctx = canvasRef.current?.getContext('2d');
    if (!ctx) return;
    const pt = getCoords(e);
    ctx.lineTo(pt.x, pt.y);
    ctx.stroke();
  };

  const onCanvasUp = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!drawing) return;
    setDrawing(false);
    const ctx = canvasRef.current?.getContext('2d');
    const start = startRef.current;
    if (!ctx || !start) return;
    const pt = getCoords(e);
    if (editorTool === 'box') {
      ctx.strokeStyle = getComputedStyle(document.documentElement).getPropertyValue('--state-error').trim();
      ctx.lineWidth = 3;
      ctx.strokeRect(start.x, start.y, pt.x - start.x, pt.y - start.y);
    } else if (editorTool === 'redact') {
      ctx.fillStyle = 'black';
      ctx.fillRect(start.x, start.y, pt.x - start.x, pt.y - start.y);
    }
    startRef.current = null;
  };

  const clearCanvas = () => {
    const c = canvasRef.current;
    if (!c) return;
    const ctx = c.getContext('2d');
    if (!ctx) return;
    ctx.clearRect(0, 0, c.width, c.height);
  };

  const saveEditedCanvas = async () => {
    const c = canvasRef.current;
    if (!c) return;
    setError(null);
    try {
      const dataUrl = c.toDataURL('image/png');
      const item = await safeInvoke<ScreenshotHistoryItem>('save_edited_screenshot', { dataUrl });
      setNotice(`Saved edited image (${item.id}).`);
      await loadState();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleSaveAnnotationBundle = async () => {
    setError(null);
    try {
      const pkg = await safeInvoke<{ manifest_path: string }>('save_annotation_package', {
        transcript: annotationText.trim(),
        framePaths: items.slice(0, 3).map((i) => i.path).filter(Boolean),
        strokesJson: JSON.stringify({ tool: editorTool }),
      });
      setNotice(`Saved .dexannotation package: ${pkg.manifest_path}`);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-4xl mx-auto space-y-6">
        <SectionHeading
          title="Capture & Annotate"
          description="Take privacy-gated screenshots, edit images, extract screen text (OCR), and record annotated sessions."
          action={
            recording.recording ? (
              <Badge tone="error">RECORDING ({recording.kind})</Badge>
            ) : (
              <Badge tone="neutral">Recording off</Badge>
            )
          }
        />

        {error && <ErrorBanner message={error} onDismiss={() => setError(null)} />}
        {notice && (
          <div className="px-3.5 py-2.5 rounded-[var(--radius-md)] bg-[var(--success-soft)] border border-[var(--success-border)] text-[var(--success)] text-xs">
            {notice}
          </div>
        )}

        {/* Screenshot Capture */}
        <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
          <div className="flex flex-wrap items-center gap-2">
            <Button size="sm" variant="primary" leftIcon={<Camera className="w-3.5 h-3.5" />} onClick={() => void handleCapture('fullscreen')}>
              Full Screen
            </Button>
            <Button size="sm" variant="secondary" onClick={() => void handleCapture('window')}>
              Active Window
            </Button>
            <Button size="sm" variant="secondary" onClick={() => void handleCapture('area')}>
              Area
            </Button>
          </div>
          <Switch
            label="Save 7-day screenshot history (opt-in)"
            description="Off by default. When enabled, captures are stored locally and pruned automatically after 7 days."
            checked={historyEnabled}
            onChange={(v) => void handleToggleHistory(v)}
          />
        </section>

        {/* Still Image Editor & Annotate */}
        <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
              <PenTool className="w-4 h-4 text-[var(--accent)]" />
              Image Editor & Annotation Canvas
            </h3>
            <div className="flex flex-wrap items-center gap-1.5">
              {(['pen', 'box', 'redact', 'text'] as EditorTool[]).map((tool) => (
                <Button
                  key={tool}
                  size="sm"
                  variant={editorTool === tool ? 'primary' : 'secondary'}
                  onClick={() => setEditorTool(tool)}
                >
                  {tool}
                </Button>
              ))}
              <Button size="sm" variant="ghost" leftIcon={<Eraser className="w-3.5 h-3.5" />} onClick={clearCanvas}>
                Clear
              </Button>
              <Button size="sm" variant="secondary" leftIcon={<Save className="w-3.5 h-3.5" />} onClick={() => void saveEditedCanvas()}>
                Save PNG
              </Button>
            </div>
          </div>

          <canvas
            ref={canvasRef}
            width={640}
            height={220}
            onMouseDown={onCanvasDown}
            onMouseMove={onCanvasMove}
            onMouseUp={onCanvasUp}
            onMouseLeave={() => setDrawing(false)}
            className="w-full h-56 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-app)] cursor-crosshair"
          />

          <div className="flex flex-col sm:flex-row gap-2">
            <Input
              placeholder="Narration / annotation text label…"
              value={annotationText}
              onChange={(e) => setAnnotationText(e.target.value)}
            />
            <Button size="sm" variant="secondary" onClick={() => void handleSaveAnnotationBundle()}>
              Save .dexannotation
            </Button>
          </div>
        </section>

        {/* OCR & Recording */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
              <ScanText className="w-4 h-4 text-[var(--accent)]" />
              Copy Text From Screen (OCR)
            </h3>
            <p className="text-[12px] text-[var(--text-muted)]">
              Disabled: Windows.Media.Ocr engine is not yet implemented live.
            </p>
            <div className="flex gap-2">
              <Input
                placeholder="Path to captured PNG…"
                value={ocrPath}
                disabled
                onChange={(e) => setOcrPath(e.target.value)}
              />
              <Button size="sm" variant="secondary" disabled onClick={() => void handleOcr()}>
                Extract
              </Button>
            </div>
            {ocrResult && (
              <pre className="p-2.5 rounded bg-[var(--bg-elevated)] text-xs font-mono text-[var(--text-secondary)] whitespace-pre-wrap">
                {ocrResult}
              </pre>
            )}
          </section>

          <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
              <Film className="w-4 h-4 text-[var(--accent)]" />
              Screen Recording & Narrate
            </h3>
            <label className="flex items-start gap-2 text-xs text-[var(--text-secondary)] cursor-pointer">
              <input
                type="checkbox"
                checked={consentChecked}
                onChange={(e) => setConsentChecked(e.target.checked)}
                className="mt-0.5"
              />
              <span>I confirm explicit consent to record screen/audio locally.</span>
            </label>
            <div className="flex flex-wrap gap-2">
              {recording.recording ? (
                <Button size="sm" variant="danger" leftIcon={<Square className="w-3.5 h-3.5" />} onClick={() => void handleStopRecording()}>
                  Stop Recording
                </Button>
              ) : (
                <>
                  <Button size="sm" variant="secondary" disabled={!consentChecked} onClick={() => void handleStartRecording('screen')}>
                    Start Screen Recording
                  </Button>
                  <Button size="sm" variant="secondary" disabled={!consentChecked} onClick={() => void handleStartRecording('annotate')}>
                    Start Annotate
                  </Button>
                </>
              )}
            </div>
          </section>
        </div>

        {/* History */}
        <section className="space-y-3 pb-4">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              Screenshot History ({items.length})
            </h3>
            {items.length > 0 && (
              <Button
                size="sm"
                variant="ghost"
                onClick={() => void safeInvoke('clear_screenshot_history').then(loadState).catch((e) => setError(String(e)))}
              >
                Clear All
              </Button>
            )}
          </div>
          {items.length === 0 ? (
            <EmptyState
              icon={<Camera className="w-5 h-5" />}
              title="No saved screenshots"
              description="Enable opt-in 7-day screenshot history above to keep captures here."
            />
          ) : (
            <div className="space-y-2">
              {items.map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-[var(--radius-md)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs"
                >
                  <div className="min-w-0 truncate">
                    <span className="font-medium text-[var(--text-primary)]">{item.mode}</span>
                    <span className="mx-2 text-[var(--text-muted)]">{item.width}x{item.height}</span>
                    <span className="font-mono text-[var(--text-muted)]">{item.path}</span>
                  </div>
                  <button
                    type="button"
                    aria-label={`Delete screenshot ${item.id}`}
                    onClick={() => void safeInvoke('delete_screenshot_history_item', { id: item.id }).then(loadState).catch((e) => setError(String(e)))}
                    className="text-[var(--text-muted)] hover:text-[var(--error)] cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
