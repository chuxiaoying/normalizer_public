class Stock {
    static int total(int[] quantities) {
        int total;
        /* @normalizer-ir
           total = sum from quantities as group
                   yield sum from group as quantity yield quantity
        */
        return total;
    }
}
