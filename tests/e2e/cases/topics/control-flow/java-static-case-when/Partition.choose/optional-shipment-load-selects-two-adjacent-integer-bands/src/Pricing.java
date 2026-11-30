import normalizer.intrinsics.N;

class Load { int units; }
class Shipment { @N.Nullable Load load; }

class Pricing {
    static int band(Shipment parcel) {
        if (parcel.load != null && parcel.load.units <= 3) return 1;
        if (parcel.load != null && parcel.load.units >= 4) return 2;
        if (parcel.load == null) return 7;
        return 4;
    }
}
