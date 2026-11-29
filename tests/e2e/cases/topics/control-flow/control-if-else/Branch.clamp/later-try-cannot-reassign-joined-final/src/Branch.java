class Branch {
    static int clamp(boolean low, int left, int right) {
        final int selected;
        if (low) {
            selected = left;
        } else {
            selected = right;
        }
        try { selected = left; } finally { }
        return selected;
    }
}
