class Entry { static boolean read() { int[] counts = new int[]{2}; Object same = counts; return same == counts && counts == same; } }
