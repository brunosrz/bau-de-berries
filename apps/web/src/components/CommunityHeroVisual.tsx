import { motion } from 'motion/react';
import {
  BookOpenText,
  Gamepad2,
  Megaphone,
  MessagesSquare,
  UsersRound,
} from 'lucide-react';
import { m } from '../paraglide/messages.js';
import { PointerTilt } from './PointerTilt.js';

const admins = [
  { mark: 'B', color: 'bg-rose-400' },
  { mark: 'D', color: 'bg-sky-400' },
  { mark: 'L', color: 'bg-violet-400' },
  { mark: 'P', color: 'bg-amber-400' },
  { mark: 'K', color: 'bg-emerald-400' },
];

export function CommunityHeroVisual() {
  return (
    <PointerTilt className="relative mx-auto aspect-square w-full max-w-[35rem]">
      <img
        src="/hero-community.svg"
        alt=""
        aria-hidden="true"
        className="absolute inset-0 size-full object-contain"
      />

      <motion.div
        initial={{ opacity: 0, y: 16, scale: 0.98 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ duration: 0.65, delay: 0.12 }}
        className="absolute inset-x-[8%] top-1/2 -translate-y-1/2 overflow-hidden rounded-[1.6rem] border border-white/10 bg-[#111114]/90 shadow-2xl shadow-black/50 backdrop-blur-xl"
      >
        <div className="flex items-center justify-between border-b border-white/10 px-4 py-3 sm:px-5">
          <div className="flex items-center gap-2.5">
            <span className="flex gap-1.5" aria-hidden="true">
              <i className="size-2 rounded-full bg-rose-400/80" />
              <i className="size-2 rounded-full bg-amber-300/80" />
              <i className="size-2 rounded-full bg-emerald-300/80" />
            </span>
            <span className="font-mono text-[9px] tracking-[0.16em] text-white/45 uppercase sm:text-[10px]">
              {m.hero_art_window()}
            </span>
          </div>
          <span className="rounded-full border border-emerald-300/20 bg-emerald-300/10 px-2 py-1 font-mono text-[8px] tracking-widest text-emerald-200/80 uppercase sm:text-[9px]">
            {m.hero_art_status()}
          </span>
        </div>

        <div className="p-4 sm:p-5">
          <div className="flex items-center gap-3 rounded-2xl border border-white/8 bg-white/[0.035] p-3 sm:gap-4 sm:p-4">
            <div className="grid size-11 shrink-0 place-items-center rounded-xl bg-gradient-to-br from-amber-200/20 via-rose-300/20 to-violet-300/20 text-amber-100 sm:size-14">
              <Gamepad2 size={25} strokeWidth={1.6} />
            </div>
            <div className="min-w-0">
              <p className="text-xs font-semibold text-white/90 sm:text-sm">
                {m.hero_art_focus()}
              </p>
              <p className="mt-1 text-[10px] leading-relaxed text-white/45 sm:text-xs">
                {m.hero_art_focus_detail()}
              </p>
            </div>
          </div>

          <div className="mt-3 grid grid-cols-3 gap-2 sm:mt-4 sm:gap-2.5">
            <div className="rounded-xl border border-white/8 bg-white/[0.025] px-2 py-3 text-center sm:py-3.5">
              <BookOpenText
                size={17}
                className="mx-auto text-amber-200"
                aria-hidden="true"
              />
              <p className="mt-2 text-[9px] font-medium text-white/65 sm:text-[10px]">
                {m.hero_art_tutorials()}
              </p>
            </div>
            <div className="rounded-xl border border-white/8 bg-white/[0.025] px-2 py-3 text-center sm:py-3.5">
              <MessagesSquare
                size={17}
                className="mx-auto text-rose-200"
                aria-hidden="true"
              />
              <p className="mt-2 text-[9px] font-medium text-white/65 sm:text-[10px]">
                {m.hero_art_consulting()}
              </p>
            </div>
            <div className="rounded-xl border border-white/8 bg-white/[0.025] px-2 py-3 text-center sm:py-3.5">
              <Megaphone
                size={17}
                className="mx-auto text-violet-200"
                aria-hidden="true"
              />
              <p className="mt-2 text-[9px] font-medium text-white/65 sm:text-[10px]">
                {m.hero_art_showcase()}
              </p>
            </div>
          </div>
        </div>
      </motion.div>

      <motion.div
        initial={{ opacity: 0, x: 12 }}
        animate={{ opacity: 1, x: 0 }}
        transition={{ duration: 0.55, delay: 0.42 }}
        className="absolute top-[10%] right-0 flex items-center gap-2.5 rounded-2xl border border-white/10 bg-[#16151b]/95 px-3 py-2.5 shadow-xl shadow-black/30 backdrop-blur sm:gap-3 sm:px-4 sm:py-3"
      >
        <span className="grid size-8 place-items-center rounded-xl bg-violet-300/10 text-violet-200 sm:size-9">
          <UsersRound size={17} aria-hidden="true" />
        </span>
        <span>
          <span className="block text-base leading-none font-semibold tracking-tight text-white sm:text-lg">
            350
          </span>
          <span className="mt-1 block font-mono text-[8px] tracking-[0.12em] text-white/45 uppercase sm:text-[9px]">
            {m.hero_stamp()}
          </span>
        </span>
      </motion.div>

      <motion.div
        initial={{ opacity: 0, x: -12 }}
        animate={{ opacity: 1, x: 0 }}
        transition={{ duration: 0.55, delay: 0.55 }}
        className="absolute bottom-[9%] left-0 rounded-2xl border border-white/10 bg-[#16151b]/95 px-3 py-2.5 shadow-xl shadow-black/30 backdrop-blur sm:px-4 sm:py-3"
      >
        <div className="flex items-center gap-2.5 sm:gap-3">
          <div className="flex -space-x-2" aria-hidden="true">
            {admins.map((admin) => (
              <span
                key={admin.mark}
                className={`grid size-7 place-items-center rounded-full border-2 border-[#16151b] ${admin.color} text-[9px] font-bold text-zinc-950 sm:size-8`}
              >
                {admin.mark}
              </span>
            ))}
          </div>
          <span className="font-mono text-[8px] tracking-[0.12em] text-white/55 uppercase sm:text-[9px]">
            {m.hero_art_admins()}
          </span>
        </div>
      </motion.div>
    </PointerTilt>
  );
}
