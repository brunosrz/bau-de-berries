import { useState } from 'react';
import Markdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { m } from '../src/paraglide/messages';
import { youtubeVideoId } from './youtube';

function Video({ id }: { id: string }) {
  const [playing, setPlaying] = useState(false);
  return (
    <span className="video">
      {playing ? (
        <iframe
          src={'https://www.youtube-nocookie.com/embed/' + id + '?autoplay=1'}
          title="YouTube"
          allow="accelerometer; autoplay; encrypted-media; gyroscope; picture-in-picture"
          referrerPolicy="strict-origin-when-cross-origin"
          allowFullScreen
        />
      ) : (
        <button onClick={() => setPlaying(true)}>
          {m.social_play_video()}
        </button>
      )}
    </span>
  );
}

export function SocialMarkdown({ children }: { children: string }) {
  return (
    <Markdown
      remarkPlugins={[remarkGfm]}
      components={{
        a: ({ href, children }) => {
          const id = youtubeVideoId(href);
          return id ? (
            <Video id={id} />
          ) : (
            <a href={href} target="_blank" rel="noopener noreferrer">
              {children}
            </a>
          );
        },
      }}
    >
      {children}
    </Markdown>
  );
}
