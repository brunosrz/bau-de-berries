import { create } from 'zustand';

type FeedFilter = 'all' | 'trending' | 'new';
type Store = {
  filter: FeedFilter;
  liked: number[];
  setFilter: (filter: FeedFilter) => void;
  toggleLike: (id: number) => void;
};

export const useZueiraStore = create<Store>((set) => ({
  filter: 'all',
  liked: [],
  setFilter: (filter) => set({ filter }),
  toggleLike: (id) =>
    set((state) => ({
      liked: state.liked.includes(id)
        ? state.liked.filter((item) => item !== id)
        : [...state.liked, id],
    })),
}));
