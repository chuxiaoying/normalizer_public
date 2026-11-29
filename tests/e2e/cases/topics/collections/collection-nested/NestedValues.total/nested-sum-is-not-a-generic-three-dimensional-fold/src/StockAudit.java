class StockAudit {
    static int count(int[][][] warehouses) {
        int total;
        /* @normalizer-ir
           total = sum from warehouses as warehouse
                    yield sum from warehouse as aisle
                          yield sum from aisle as bin yield bin
        */
        return total;
    }
}
