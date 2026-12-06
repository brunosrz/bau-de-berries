type HeroBackdropProps = {
  primaryColor?: string;
  secondaryColor?: string;
};

export function HeroBackdrop({
  primaryColor = 'rgba(117, 66, 170, 0.2)',
  secondaryColor = 'rgba(207, 67, 71, 0.12)',
}: HeroBackdropProps) {
  return (
    <div
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 -z-10"
      style={{
        backgroundImage: `radial-gradient(ellipse at 78% 45%, ${primaryColor}, transparent 37%), radial-gradient(ellipse at 12% 78%, ${secondaryColor}, transparent 32%)`,
      }}
    />
  );
}
