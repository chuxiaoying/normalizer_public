class NestedLoop {
    static int count(int base) {
        int count = 0;
        for (int aisle = 0; aisle < 24; aisle++) {
            for (int shelf = 0; shelf < 24; shelf++) {
                for (int slot = 0; slot < 100; slot++) {
                    if (slot == 0) {
                        if (shelf == 0) count += aisle;
                    } else {
                        if (slot < 12) count += slot;
                        else count++;
                    }
                }
            }
        }
        return count + base;
    }
}
