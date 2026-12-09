import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRef, useState, type DragEvent } from 'react';
import { m } from '../paraglide/messages.js';
import {
  getForumMedia,
  uploadForumMedia,
  type ForumMedia,
} from '@baudeberries/api-client/graphql';

type ForumMediaPickerProps = {
  accountId: string;
  csrfToken: string;
  onInsert: (media: ForumMedia) => void;
};

const ACCEPTED_IMAGE_TYPES = 'image/png,image/jpeg,image/webp,image/avif';

export function ForumMediaPicker({
  accountId,
  csrfToken,
  onInsert,
}: ForumMediaPickerProps) {
  const queryClient = useQueryClient();
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [uploadFailed, setUploadFailed] = useState(false);
  const media = useQuery({
    queryKey: ['forum-media', accountId],
    queryFn: getForumMedia,
  });
  const upload = useMutation({
    mutationFn: (file: File) => uploadForumMedia(file, csrfToken),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: ['forum-media', accountId],
      });
    },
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
      aria-labelledby="forum-media-title"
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
            id="forum-media-title"
            className="text-sm font-semibold text-white"
          >
            {m.forum_media_title()}
          </h3>
          <p className="mt-1 text-xs leading-5 text-white/50">
            {m.forum_media_limits()}
          </p>
        </div>
        <button
          type="button"
          onClick={() => fileInputRef.current?.click()}
          disabled={upload.isPending}
          className="min-h-10 rounded-full border border-white/20 px-4 text-xs font-semibold text-white transition hover:border-sky-200/60 disabled:opacity-50"
        >
          {upload.isPending
            ? m.forum_media_uploading()
            : m.forum_media_select()}
        </button>
        <input
          ref={fileInputRef}
          type="file"
          accept={ACCEPTED_IMAGE_TYPES}
          multiple
          className="sr-only"
          onChange={(event) => void handleFiles(event.currentTarget.files)}
          aria-label={m.forum_media_select()}
        />
      </div>
      <div
        className={`mt-3 rounded-xl border border-dashed p-4 text-center text-xs transition ${isDragging ? 'border-sky-200 bg-sky-200/10 text-sky-100' : 'border-white/15 text-white/45'}`}
      >
        {m.forum_media_drop()}
      </div>
      {uploadFailed ? (
        <p className="mt-3 text-xs text-rose-200" role="alert">
          {m.forum_media_error()}
        </p>
      ) : null}
      {media.isError ? (
        <p className="mt-3 text-xs text-rose-200" role="alert">
          {m.forum_media_library_error()}
        </p>
      ) : null}
      {media.isPending ? (
        <p className="mt-3 text-xs text-white/45" role="status">
          {m.forum_media_loading()}
        </p>
      ) : media.data?.length ? (
        <div className="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-3">
          {media.data.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => onInsert(item)}
              aria-label={m.forum_media_insert({ name: item.originalName })}
              className="overflow-hidden rounded-xl border border-white/10 text-left transition hover:border-sky-200/60 focus-visible:outline-2 focus-visible:outline-sky-200"
            >
              <img
                src={item.url}
                crossOrigin="use-credentials"
                alt=""
                loading="lazy"
                className="h-24 w-full bg-black/25 object-cover"
              />
              <span className="block truncate px-2 py-2 text-[11px] text-white/70">
                {item.originalName}
              </span>
            </button>
          ))}
        </div>
      ) : (
        <p className="mt-3 text-xs text-white/45">{m.forum_media_empty()}</p>
      )}
      <p className="mt-3 text-[11px] leading-5 text-white/40">
        {m.forum_media_publication_notice()}
      </p>
    </section>
  );
}
