class System {
    static boolean consistent(int first, int second) {
        if ((first >= second + 2) & (first <= second + 3)) {
            return first == second + 3;
        }
        return false;
    }
}
