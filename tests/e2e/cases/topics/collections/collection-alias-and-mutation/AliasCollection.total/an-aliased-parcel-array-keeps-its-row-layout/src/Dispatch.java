class Parcel {
    boolean ready;
    int units;
}
class Dispatch {
    static int readyUnits(Parcel[] parcels) {
        Parcel[] pending = parcels;
        int total;
        /* @normalizer-ir total = sum from pending as p where p.ready yield p.units */
        return total;
    }
}
