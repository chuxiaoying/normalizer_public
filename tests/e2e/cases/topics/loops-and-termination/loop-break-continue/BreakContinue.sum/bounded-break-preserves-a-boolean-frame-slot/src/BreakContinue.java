class BreakContinue {
    static boolean sum(int limit, boolean selected) {
        boolean result = false;
        for (int index = 0; index < limit; index++) {
            if (index == 2) break;
            result = selected;
        }
        return result;
    }
}
