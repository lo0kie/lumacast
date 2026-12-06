import { RouterProvider } from 'react-router-dom';

import { usePreventLinkDrag } from './hooks/usePreventLinkDrag';
import { router } from './routes';

export function App() {
  usePreventLinkDrag();

  return <RouterProvider router={router} />;
}
