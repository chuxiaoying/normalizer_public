import normalizer.intrinsics.N;
class NoticeRow { int id; @N.Nullable String label; }
class DeliveryService {
    static int run() {
        NoticeRow[] notices;
        /* @normalizer-ir
           notices = from notice as row yield { id: row.id, label: row.memo }
        */
        int missing;
        /* @normalizer-ir missing = count from notices as row where row.memo IS NULL */
        return missing;
    }
}
