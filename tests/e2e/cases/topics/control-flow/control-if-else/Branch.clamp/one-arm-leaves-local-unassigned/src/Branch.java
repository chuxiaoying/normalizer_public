class Branch {
    static int clamp(boolean low, int left, int right) {
        final int selected;
        if (low) {
            selected = left;
        } else {
            // No value on this arm.
        }
        return selected;
    }
}
