class Parcel { int units; }
class Parcels {
    static int adjusted(Parcel[] parcels, boolean insured, int fee) {
        int charge = insured ? fee : 0;
        int total;
        /* @normalizer-ir total = sum from parcels as parcel yield parcel.units + charge */
        return total;
    }
}
