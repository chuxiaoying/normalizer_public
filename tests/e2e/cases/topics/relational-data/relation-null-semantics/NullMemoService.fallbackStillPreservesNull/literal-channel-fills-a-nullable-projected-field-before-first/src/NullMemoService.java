import normalizer.intrinsics.N;

class DeliveryRow {
    int id;
    @N.Nullable String channel;
}

class NullMemoService {
    static String fallbackStillPreservesNull(String fallback) {
        // delivery.id is a unique stable order key.
        DeliveryRow[] queued;
        /* @normalizer-ir
           queued = from delivery as stored order by stored.id
               yield { id: stored.id, channel: "sms" }
        */
        String selected;
        /* @normalizer-ir selected = first from queued as current yield current.channel else fallback */
        return selected;
    }
}
