class Charge {
    static void adjust(int... costs) {
        costs[0] += 10;
    }

    static int quote(boolean reuse) {
        int[] costs = {4};
        if (reuse) adjust(costs);
        else adjust(costs[0]);
        return costs[0];
    }
}
