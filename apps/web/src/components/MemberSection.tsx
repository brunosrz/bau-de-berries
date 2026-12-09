import { motion } from 'motion/react';
import type { ReactNode } from 'react';

export type Member = {
  number: string;
  name: string;
  role: string;
  color: 'rose' | 'blue' | 'violet' | 'amber' | 'mint';
  mark: string;
  intro: string;
  footer: string;
  paragraphs: [string, string];
  reverse?: boolean;
};

export function MemberSection({ member }: { member: Member }) {
  return (
    <section
      id={member.number}
      className="scroll-mt-24 px-5 py-8 sm:px-8 sm:py-10"
    >
      <motion.article
        initial={{ opacity: 0, y: 32 }}
        whileInView={{ opacity: 1, y: 0 }}
        viewport={{ once: true, amount: 0.2 }}
        transition={{ duration: 0.55, ease: 'easeOut' }}
        className={`member-panel ${member.reverse ? 'member-panel--reverse' : ''} member-${member.color} mx-auto grid max-w-6xl overflow-hidden rounded-[2rem] border border-white/10 shadow-2xl shadow-black/20 lg:min-h-[28rem]`}
      >
        <div
          className={`member-identity relative flex min-h-72 flex-col justify-between overflow-hidden p-7 sm:p-10 ${member.reverse ? 'lg:order-2' : ''}`}
        >
          <div className="absolute -top-16 -right-12 size-64 rounded-full border border-white/15" />
          <div className="absolute -bottom-32 -left-16 size-72 rounded-full border border-white/10" />
          <span className="relative font-mono text-xs tracking-[0.3em] text-white/60">
            ADMIN // {member.number}
          </span>
          <div className="relative mt-12">
            <div className="member-mark mb-6 grid size-24 place-items-center rounded-3xl border border-white/20 bg-black/10 text-4xl font-black tracking-tighter shadow-inner sm:size-28 sm:text-5xl">
              {member.mark}
            </div>
            <h2 className="font-display text-5xl font-semibold tracking-[-0.07em] sm:text-6xl">
              {member.name}
            </h2>
            <p className="mt-3 max-w-xs text-sm leading-relaxed font-medium text-white/70 sm:text-base">
              {member.role}
            </p>
          </div>
          <span className="relative mt-10 font-mono text-[10px] tracking-[0.24em] text-white/50 uppercase">
            {member.intro}
          </span>
        </div>

        <div
          className={`flex flex-col justify-center gap-5 p-7 sm:p-10 lg:p-12 ${member.reverse ? 'lg:order-1' : ''}`}
        >
          <p className="text-lg leading-relaxed font-medium text-white sm:text-xl">
            {member.paragraphs[0]}
          </p>
          <p className="text-sm leading-7 text-white/70 sm:text-base sm:leading-8">
            {member.paragraphs[1]}
          </p>
          <div className="mt-3 flex items-center gap-3 font-mono text-[10px] tracking-[0.2em] text-white/45 uppercase">
            <span className="h-px w-10 bg-white/30" />
            {member.footer}
          </div>
        </div>
      </motion.article>
    </section>
  );
}

export function MemberPage({ children }: { children: ReactNode }) {
  return <div className="members-list">{children}</div>;
}
