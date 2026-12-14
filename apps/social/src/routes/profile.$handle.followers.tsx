import { createFileRoute } from '@tanstack/react-router';
import { SocialConnections } from '../components/SocialConnections.js';

export const Route = createFileRoute('/profile/$handle/followers')({
  component: () => (
    <SocialConnections handle={Route.useParams().handle} section="followers" />
  ),
});
