class System {
    static boolean consistent(int first, int second) {
        return (first > second + 2) & (second > first - 1);
    }
}
