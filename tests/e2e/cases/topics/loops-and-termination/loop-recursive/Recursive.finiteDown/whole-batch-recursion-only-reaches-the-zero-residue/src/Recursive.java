class Recursive {
    private static int deliveryBatches(int parcels) {
        if (parcels <= 0) return 0;
        return deliveryBatches(parcels - 3) + 6;
    }
    static int finiteDown(boolean expanded) {
        int completeBatches = expanded ? 3 : 1;
        return deliveryBatches(completeBatches * 3);
    }
}
