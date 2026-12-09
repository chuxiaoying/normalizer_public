class Guard {
    static int allowed(int next, boolean choose) {
        int left = next;
        int right = next;
        int ignored = choose ? (++left + right++) : (++right + left++);
        return left + left + right;
    }
}
