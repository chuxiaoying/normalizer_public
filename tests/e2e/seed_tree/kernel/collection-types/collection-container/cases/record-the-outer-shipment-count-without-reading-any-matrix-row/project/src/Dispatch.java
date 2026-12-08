import normalizer.intrinsics.N;

class Manifest { int shipmentCount; }

class Dispatch {
    static boolean recordCount(int[][] shipments, Manifest manifest) {
        int count;
        /* @normalizer-ir count = count from [0, N.length(shipments)) */
        manifest.shipmentCount = count;
        return true;
    }
}
