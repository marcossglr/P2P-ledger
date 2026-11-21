import { useEffect, useRef, useCallback } from 'react';

/**
 * Hook para manejar timeouts seguros que se limpian automáticamente
 * al desmontar el componente o al ser reprogramados, previniendo memory leaks.
 */
export function useSafeTimeout() {
  const timeoutMapRef = useRef(new Map());

  const setSafeTimeout = useCallback((keyOrCallback, delayOrCallback, maybeDelay) => {
    let key;
    let callback;
    let delay;

    if (typeof keyOrCallback === 'function') {
      key = 'default';
      callback = keyOrCallback;
      delay = delayOrCallback;
    } else {
      key = keyOrCallback;
      callback = delayOrCallback;
      delay = maybeDelay;
    }

    if (timeoutMapRef.current.has(key)) {
      clearTimeout(timeoutMapRef.current.get(key));
    }

    const id = setTimeout(() => {
      timeoutMapRef.current.delete(key);
      callback();
    }, delay);

    timeoutMapRef.current.set(key, id);
    return id;
  }, []);

  const clearSafeTimeout = useCallback((key = 'default') => {
    if (timeoutMapRef.current.has(key)) {
      clearTimeout(timeoutMapRef.current.get(key));
      timeoutMapRef.current.delete(key);
    }
  }, []);

  const clearAllTimeouts = useCallback(() => {
    timeoutMapRef.current.forEach((id) => clearTimeout(id));
    timeoutMapRef.current.clear();
  }, []);

  useEffect(() => {
    return () => {
      timeoutMapRef.current.forEach((id) => clearTimeout(id));
      timeoutMapRef.current.clear();
    };
  }, []);

  return { setSafeTimeout, clearSafeTimeout, clearAllTimeouts };
}
