import { useMutation } from '@tanstack/react-query';
import { useRef, useState, type DragEvent } from 'react';
import { m } from '../paraglide/messages.js';
import {
  uploadSocialMedia,
  type SocialMedia,
} from '@baudeberries/api-client/graphql';

type SocialMediaPickerProps = {
  csrfToken: string;
  onInsert: (media: SocialMedia) => void;
};

const ACCEPTED_IMAGE_TYPES = 'image/png,image/jpeg,image/webp,image/avif';

export function SocialMediaPicker({
  csrfToken,
  onInsert,
}: SocialMediaPickerProps) {
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [uploadFailed, setUploadFailed] = useState(false);
  const upload = useMutation({
    mutationFn: (file: File) => uploadSocialMedia(file, csrfToken),
  });

  async function handleFiles(files: FileList | File[] | null) {
    if (!files?.length) return;
    setUploadFailed(false);
    try {
      for (const file of Array.from(files)) {
        const uploadedMedia = await upload.mutateAsync(file);
        onInsert(uploadedMedia);
      }
    } catch {
      setUploadFailed(true);
    } finally {
      if (fileInputRef.current) fileInputRef.current.value = '';
    }
  }

  function handleDrop(event: DragEvent<HTMLDivElement>) {
    event.preventDefault();
    setIsDragging(false);
    void handleFiles(event.dataTransfer.files);
  }

  return (
    <section
      aria-labelledby="social-media-title"
      className="mt-5 rounded-2xl border border-white/10 bg-black/15 p-4"
      onDragEnter={(event) => {
        event.preventDefault();
        setIsDragging(true);
      }}
      onDragOver={(event) => event.preventDefault()}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
          setIsDragging(false);
        }
      }}
      onDrop={handleDrop}
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3
            id="social-media-title"
            className="text-sm font-semibold text-white"
          >
            {m.social_media_title()}
          </h3>
          <p className="mt-1 text-xs leading-5 text-white/50">
            {m.social_media_limits()}
          </p>
        </div>
        <button
          type="button"
          onClick={() => fileInputRef.current?.click()}
          disabled={upload.isPending}
          className="min-h-10 rounded-full border border-white/20 px-4 text-xs font-semibold text-white transition hover:border-sky-200/60 disabled:opacity-50"
        >
          {upload.isPending
            ? m.social_media_uploading()
            : m.social_media_select()}
        </button>
        <input
          ref={fileInputRef}
          type="file"
          accept={ACCEPTED_IMAGE_TYPES}
          multiple
          className="sr-only"
          onChange={(event) => void handleFiles(event.currentTarget.files)}
          aria-label={m.social_media_select()}
        />
      </div>
      <div
        className={`mt-3 rounded-xl border border-dashed p-4 text-center text-xs transition ${isDragging ? 'border-sky-200 bg-sky-200/10 text-sky-100' : 'border-white/15 text-white/45'}`}
      >
        {m.social_media_drop()}
      </div>
      {uploadFailed ? (
        <p className="mt-3 text-xs text-rose-200" role="alert">
          {m.social_media_error()}
        </p>
      ) : null}
      <p className="mt-3 text-[11px] leading-5 text-white/40">
        {m.social_media_publication_notice()}
      </p>
    </section>
  );
}
