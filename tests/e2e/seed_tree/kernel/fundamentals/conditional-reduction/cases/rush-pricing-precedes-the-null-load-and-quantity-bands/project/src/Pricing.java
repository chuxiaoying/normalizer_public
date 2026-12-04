import normalizer.intrinsics.N;

class Load { int units; }
class Shipment { @N.Nullable Load load; }

class Pricing {
    static int band(Shipment parcel, boolean rush) {
        if (rush) return 17;
        if (parcel.load == null) return 7;
        if (parcel.load.units < 4) return 1;
        return 2;
    }
}
