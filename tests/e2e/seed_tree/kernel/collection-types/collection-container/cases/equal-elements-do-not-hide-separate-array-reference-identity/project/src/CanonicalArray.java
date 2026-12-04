class CanonicalArray {
    static int sized(boolean independent, int value) {
        int[] first = { value };
        int[] selected = independent ? new int[] { value } : first;
        if (first != selected) {
            return selected[0];
        }
        return 5;
    }
}
