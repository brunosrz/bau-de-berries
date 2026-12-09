import { Slot } from '@radix-ui/react-slot';
import type { ComponentPropsWithoutRef } from 'react';

type ButtonProps = ComponentPropsWithoutRef<'button'> & {
  asChild?: boolean;
};

export function Button({
  asChild = false,
  className = '',
  ...props
}: ButtonProps) {
  const Component = asChild ? Slot : 'button';
  const classes = [
    'inline-flex items-center justify-center rounded-md border border-current px-3 py-2 text-sm font-medium transition-opacity',
    'hover:opacity-80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-current',
    'disabled:pointer-events-none disabled:opacity-50',
    className,
  ]
    .filter(Boolean)
    .join(' ');

  return <Component className={classes} {...props} />;
}
