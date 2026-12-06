import type { ImgHTMLAttributes, SyntheticEvent } from 'react';
import { PointerTilt } from './PointerTilt.js';

type FallbackImageProps = Omit<
  ImgHTMLAttributes<HTMLImageElement>,
  'src' | 'srcSet'
> & {
  webpSrc: string;
  pngSrc: string;
};

export function FallbackImage({
  webpSrc,
  pngSrc,
  onError,
  ...imageProps
}: FallbackImageProps) {
  function handleError(event: SyntheticEvent<HTMLImageElement>) {
    const image = event.currentTarget;

    if (image.dataset.pngFallbackUsed === 'true') {
      onError?.(event);
      return;
    }

    image.dataset.pngFallbackUsed = 'true';
    image.src = pngSrc;
    onError?.(event);
  }

  return (
    <PointerTilt className="w-full">
      <img {...imageProps} src={webpSrc} onError={handleError} />
    </PointerTilt>
  );
}
