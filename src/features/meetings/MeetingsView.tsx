// Meetings & Audio/Video File Transcription View (M4)
// Meeting recording is strictly OFF by default and requires explicit consent.

import React, { useCallback, useEffect, useState } from 'react';
import { FileAudio, Mic, Search, Square, Trash2, Users } from 'lucide-react';
import { safeInvoke } from '../../services/tauriBridge';
import {
  Badge,
  Button,
  EmptyState,
  ErrorBanner,
  Input,
  SectionHeading,
  Textarea,
} from '../../components/ui';

interface TranscriptSegment {
  speaker: string;
  start_ms: number;
  text: string;
}

interface MeetingRecord {
  id: string;
  title: string;
  created_at_ms: number;
  duration_ms: number;
  segments: TranscriptSegment[];
  notes: string;
  source_file?: string | null;
}

interface MeetingStatus {
  recording: boolean;
  meeting_id?: string | null;
  title?: string | null;
  started_at_ms?: number | null;
  consent_confirmed: boolean;
}

export const MeetingsView: React.FC = () => {
  const [status, setStatus] = useState<MeetingStatus>({ recording: false, consent_confirmed: false });
  const [meetings, setMeetings] = useState<MeetingRecord[]>([]);
  const [query, setQuery] = useState('');
  const [newTitle, setNewTitle] = useState('');
  const [consentChecked, setConsentChecked] = useState(false);
  const [filePath, setFilePath] = useState('');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [notesDraft, setNotesDraft] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    try {
      const [st, list] = await Promise.all([
        safeInvoke<MeetingStatus>('get_meeting_status'),
        safeInvoke<MeetingRecord[]>('list_meetings', { query }),
      ]);
      setStatus(st ?? { recording: false, consent_confirmed: false });
      setMeetings(Array.isArray(list) ? list : []);
    } catch (e) {
      setError(String(e));
    }
  }, [query]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const selected = meetings.find((m) => m.id === selectedId) ?? null;

  useEffect(() => {
    setNotesDraft(selected?.notes ?? '');
  }, [selected?.id, selected?.notes]);

  const handleStart = async () => {
    setError(null);
    setNotice(null);
    try {
      const st = await safeInvoke<MeetingStatus>('start_meeting_recording', {
        title: newTitle.trim() || 'Meeting',
        consentConfirmed: consentChecked,
      });
      setStatus(st);
      setNewTitle('');
      setNotice('Meeting recording started locally.');
    } catch (e) {
      setError(String(e));
    }
  };

  const handleStop = async () => {
    setError(null);
    try {
      const rec = await safeInvoke<MeetingRecord>('stop_meeting_recording');
      setNotice(`Saved meeting "${rec.title}".`);
      setSelectedId(rec.id);
      await loadData();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleTranscribeFile = async () => {
    if (!filePath.trim()) return;
    setError(null);
    setNotice(null);
    try {
      const rec = await safeInvoke<MeetingRecord>('transcribe_media_file', { path: filePath.trim() });
      setFilePath('');
      setSelectedId(rec.id);
      setNotice(`Imported "${rec.title}" for local transcription.`);
      await loadData();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleSaveNotes = async () => {
    if (!selected) return;
    setError(null);
    try {
      await safeInvoke('update_meeting_notes', { id: selected.id, notes: notesDraft });
      setNotice('Saved meeting notes.');
      await loadData();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-4xl mx-auto space-y-6">
        <SectionHeading
          title="Meetings & File Transcription"
          description="Record meetings locally with consent, search speaker-labeled transcripts, and transcribe audio/video files."
          action={
            status.recording ? (
              <Badge tone="error">RECORDING</Badge>
            ) : (
              <Badge tone="neutral">Recorder off</Badge>
            )
          }
        />

        {error && <ErrorBanner message={error} onDismiss={() => setError(null)} />}
        {notice && (
          <div className="px-3.5 py-2.5 rounded-[var(--radius-md)] bg-[var(--success-soft)] border border-[var(--success-border)] text-[var(--success)] text-xs">
            {notice}
          </div>
        )}

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
              <Users className="w-4 h-4 text-[var(--accent)]" />
              Meeting Recorder (mic + system loopback)
            </h3>
            <Input
              placeholder="Meeting title…"
              value={newTitle}
              disabled={status.recording}
              onChange={(e) => setNewTitle(e.target.value)}
            />
            <label className="flex items-start gap-2 text-xs text-[var(--text-secondary)] cursor-pointer">
              <input
                type="checkbox"
                checked={consentChecked}
                onChange={(e) => setConsentChecked(e.target.checked)}
                className="mt-0.5"
              />
              <span>All participants have consented to local recording.</span>
            </label>
            <p className="text-[12px] text-[var(--text-muted)]">
              Disabled: WASAPI loopback audio capture is not yet implemented live.
            </p>
            {status.recording ? (
              <Button size="sm" variant="danger" leftIcon={<Square className="w-3.5 h-3.5" />} onClick={() => void handleStop()}>
                Stop Meeting
              </Button>
            ) : (
              <Button size="sm" variant="primary" disabled leftIcon={<Mic className="w-3.5 h-3.5" />} onClick={() => void handleStart()}>
                Start Recording
              </Button>
            )}
          </section>

          <section className="p-5 rounded-[var(--radius-xl)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
              <FileAudio className="w-4 h-4 text-[var(--accent)]" />
              Transcribe Audio / Video File
            </h3>
            <p className="text-xs text-[var(--text-muted)]">
              Supports PCM16 WAV fixtures locally. MP3/FLAC/OGG/M4A/MP4 demuxing is not yet implemented live.
            </p>
            <div className="flex gap-2">
              <Input
                placeholder="Path to media file…"
                value={filePath}
                onChange={(e) => setFilePath(e.target.value)}
              />
              <Button size="sm" variant="secondary" onClick={() => void handleTranscribeFile()}>
                Transcribe
              </Button>
            </div>
          </section>
        </div>

        {/* Search & List */}
        <section className="space-y-3 pb-4">
          <div className="flex items-center justify-between gap-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              Saved Meetings ({meetings.length})
            </h3>
            <Input
              leftSlot={<Search className="w-3.5 h-3.5" />}
              placeholder="Search meetings or transcripts…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              className="w-64 h-8"
            />
          </div>

          {meetings.length === 0 ? (
            <EmptyState
              icon={<Users className="w-5 h-5" />}
              title="No meetings recorded"
              description="Recorded meetings and transcribed files will appear here."
            />
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div className="space-y-1.5">
                {meetings.map((m) => (
                  <div
                    key={m.id}
                    className={`flex items-center justify-between gap-2 px-3 py-2.5 rounded-[var(--radius-md)] border text-xs cursor-pointer ${
                      selectedId === m.id
                        ? 'bg-[var(--accent-soft)] border-[var(--accent-border)]'
                        : 'bg-[var(--bg-surface)] border-[var(--border-subtle)]'
                    }`}
                    onClick={() => setSelectedId(m.id)}
                  >
                    <div className="min-w-0 truncate">
                      <div className="font-medium text-[var(--text-primary)] truncate">{m.title}</div>
                      <div className="text-[11px] text-[var(--text-muted)]">
                        {new Date(m.created_at_ms).toLocaleDateString()} · {m.segments.length} seg
                      </div>
                    </div>
                    <button
                      type="button"
                      aria-label={`Delete meeting ${m.title}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        void safeInvoke('delete_meeting', { id: m.id }).then(() => {
                          if (selectedId === m.id) setSelectedId(null);
                          return loadData();
                        }).catch((err) => setError(String(err)));
                      }}
                      className="text-[var(--text-muted)] hover:text-[var(--error)] cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))}
              </div>

              <div className="md:col-span-2 p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
                {!selected ? (
                  <p className="text-xs text-[var(--text-muted)]">Select a meeting to inspect transcript and notes.</p>
                ) : (
                  <>
                    <div className="font-semibold text-sm text-[var(--text-primary)]">{selected.title}</div>
                    <div className="space-y-1.5 max-h-48 overflow-y-auto">
                      {selected.segments.length === 0 ? (
                        <p className="text-xs text-[var(--text-muted)]">No transcript segments yet.</p>
                      ) : (
                        selected.segments.map((seg, i) => (
                          <div key={i} className="text-xs">
                            <span className="font-semibold text-[var(--accent)]">{seg.speaker}:</span>{' '}
                            <span className="text-[var(--text-primary)]">{seg.text}</span>
                          </div>
                        ))
                      )}
                    </div>
                    <Textarea
                      label="Notes"
                      rows={4}
                      value={notesDraft}
                      onChange={(e) => setNotesDraft(e.target.value)}
                    />
                    <Button size="sm" variant="primary" onClick={() => void handleSaveNotes()}>
                      Save Notes
                    </Button>
                  </>
                )}
              </div>
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
