import { createFileRoute } from '@tanstack/react-router';
import { ForumConnections } from '../components/ForumConnections.js';

export const Route = createFileRoute('/profile/$handle/following')({
  component: () => (
    <ForumConnections handle={Route.useParams().handle} section="following" />
  ),
});
