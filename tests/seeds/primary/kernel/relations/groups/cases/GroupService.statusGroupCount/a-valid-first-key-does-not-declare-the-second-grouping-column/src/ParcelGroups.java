class ParcelRow {
    String region;
    int declaredWeight;
}

class ParcelGroups {
    static int count(int requestedWeight) {
        ParcelRow[] parcels;
        /* @normalizer-ir parcels = from parcel as p yield { region: p.region, declaredWeight: requestedWeight } */
        int count;
        /* @normalizer-ir count = count groups from parcels as p by p.region, p.declaredWeight */
        return count;
    }
}
