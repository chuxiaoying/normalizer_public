class Guard {
    static boolean allowed(boolean left, boolean middle, boolean right) {
        return left | middle & right;
    }
}
