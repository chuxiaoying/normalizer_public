class System {
    static boolean consistent(int approved, int threshold, int shipped, int capacity, int units) {
        return ((approved < threshold) == (shipped < capacity)) & (units == 4);
    }
}
