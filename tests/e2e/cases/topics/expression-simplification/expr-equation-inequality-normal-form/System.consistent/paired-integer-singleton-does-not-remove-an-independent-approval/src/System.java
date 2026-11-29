class System {
    static boolean consistent(int first, int second, boolean approved) {
        return (first < second + 4) & approved & (first > second + 2);
    }
}
