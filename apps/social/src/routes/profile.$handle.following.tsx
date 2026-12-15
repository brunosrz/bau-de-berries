import { createFileRoute } from '@tanstack/react-router';
import { SocialConnections } from '../components/SocialConnections.js';

export const Route = createFileRoute('/profile/$handle/following')({
  component: () => (
    <SocialConnections handle={Route.useParams().handle} section="following" />
  ),
});
