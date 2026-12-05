import { useState } from 'react';
import { ExternalLink, MessageCircle } from 'lucide-react';
import { m } from '../paraglide/messages.js';

const groupUrl =
  'https://chat.whatsapp.com/GKgGPV9c7P97EZH0wgPLsL?s=cl&p=a&iam=2';

export function WhatsAppGroupLink() {
  const [open, setOpen] = useState(false);
  const [acknowledged, setAcknowledged] = useState(false);

  return (
    <>
      <button
        type="button"
        onClick={() => {
          setAcknowledged(false);
          setOpen(true);
        }}
        className="inline-flex min-h-12 items-center gap-2 rounded-full border border-white/15 bg-white/[.025] px-5 py-3 text-sm font-semibold text-white/80 transition hover:border-emerald-300/70 hover:text-emerald-200"
      >
        {m.join_group()} <ExternalLink size={14} />
      </button>
      {open ? (
        <div
          className="fixed inset-0 z-[60] grid place-items-center bg-black/70 p-4 backdrop-blur-sm"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget) setOpen(false);
          }}
        >
          <section
            role="dialog"
            aria-modal="true"
            aria-labelledby="whatsapp-notice-title"
            className="w-full max-w-lg rounded-2xl border border-white/15 bg-zinc-950 p-6 text-white shadow-2xl shadow-black/50 sm:p-7"
          >
            <div className="flex items-center gap-3">
              <span className="grid size-10 place-items-center rounded-xl border border-emerald-300/20 bg-emerald-300/10 text-emerald-200">
                <MessageCircle size={19} />
              </span>
              <h2
                id="whatsapp-notice-title"
                className="font-display text-lg font-semibold"
              >
                {m.whatsapp_notice_title()}
              </h2>
            </div>
            <p className="mt-4 text-sm leading-6 text-white/65">
              {m.whatsapp_notice_copy()}
            </p>
            <p className="mt-3 text-sm leading-6 text-white/65">
              {m.whatsapp_notice_meta()}
            </p>
            <a
              href="https://www.whatsapp.com/legal/privacy-policy"
              target="_blank"
              rel="noreferrer"
              className="mt-3 inline-flex items-center gap-1 text-xs text-sky-300 underline underline-offset-4"
            >
              {m.privacy_whatsapp_policy()} <ExternalLink size={12} />
            </a>
            <label className="mt-5 flex cursor-pointer items-start gap-3 rounded-xl border border-white/10 bg-white/[.03] p-4 text-sm leading-6 text-white/80">
              <input
                type="checkbox"
                checked={acknowledged}
                onChange={(event) =>
                  setAcknowledged(event.currentTarget.checked)
                }
                className="mt-1 size-4 shrink-0 accent-sky-400"
              />
              {m.whatsapp_notice_ack()}
            </label>
            <div className="mt-5 flex flex-wrap justify-end gap-2">
              <button
                type="button"
                onClick={() => setOpen(false)}
                className="min-h-10 rounded-full border border-white/15 px-4 text-sm text-white/75 transition hover:border-white/35 hover:text-white"
              >
                {m.whatsapp_notice_cancel()}
              </button>
              <a
                href={groupUrl}
                target="_blank"
                rel="noreferrer"
                aria-disabled={!acknowledged}
                onClick={(event) => {
                  if (!acknowledged) event.preventDefault();
                  else setOpen(false);
                }}
                className={`inline-flex min-h-10 items-center gap-2 rounded-full bg-sky-400 px-4 text-sm font-semibold text-zinc-950 transition hover:bg-sky-300 ${acknowledged ? '' : 'pointer-events-none opacity-50'}`}
              >
                {m.whatsapp_notice_continue()} <ExternalLink size={13} />
              </a>
            </div>
          </section>
        </div>
      ) : null}
    </>
  );
}
