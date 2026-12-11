import { useState, useEffect } from "react";
import { FileChoice } from "./FileChoice";
import "./FileTransfer.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

interface AudioFile {
  name: string;
  path: string;
  relative_path: string; // Path relative to source directory
}

interface DirectoryStructure {
  [key: string]: AudioFile[];
}

interface CopyProgress {
  file_name: string;
  completed: boolean;
  index: number;
  total: number;
}

function FileTransfer() {
  const [splitDuringTransfer, setSplitDuringTransfer] = useState(false);
  const [chunkMinutes, setChunkMinutes] = useState(5);
  const [cutAtSilence, setCutAtSilence] = useState(true);
  const [keepChunks, setKeepChunks] = useState(false);
  const [savePath, setSavePath] = useState("");
  const [stage, setStage] = useState("Copying");
  const [sourceDir, setSourceDir] = useState<string>("");
  const [destDir, setDestDir] = useState<string>("");
  const [files, setFiles] = useState<AudioFile[]>([]);
  const [expandedDirs, setExpandedDirs] = useState<Set<string>>(new Set([""]));
  const [shuffledDirs, setShuffledDirs] = useState<Set<string>>(new Set());
  const [currentFile, setCurrentFile] = useState<string>("");
  const [progress, setProgress] = useState<number>(0);
  const [isTransferring, setIsTransferring] = useState(false);
  const [transferMode, setTransferMode] = useState<"append" | "replace">(
    "append",
  );
  const [existingFileCount, setExistingFileCount] = useState<number>(0);

  useEffect(() => {
    const copy = listen<CopyProgress>("copy-progress", ({ payload }) => {
      setStage("Copying");
      setCurrentFile(payload.file_name);
      setProgress(
        Math.round(
          ((payload.index + (payload.completed ? 1 : 0)) * 100) / payload.total,
        ),
      );
    });
    const segment = listen<{
      file_name: string;
      progress: number;
      index: number;
      total: number;
    }>("segment-progress", ({ payload }) => {
      setStage("Preparing chunks");
      setCurrentFile(payload.file_name);
      setProgress(
        Math.round(
          ((payload.index + Math.min(100, payload.progress) / 100) * 100) /
            payload.total,
        ),
      );
    });
    return () => {
      copy.then((fn) => fn());
      segment.then((fn) => fn());
    };
  }, []);

  function toggleDirectoryOrder(dirPath: string) {
    setFiles((prevFiles) => {
      // Create a map to maintain directory order
      const filesByDir = prevFiles.reduce<Record<string, AudioFile[]>>(
        (acc, file) => {
          const dir = file.relative_path;
          if (!acc[dir]) acc[dir] = [];
          acc[dir].push(file);
          return acc;
        },
        {},
      );

      if (filesByDir[dirPath]) {
        const dirFiles = filesByDir[dirPath];
        if (shuffledDirs.has(dirPath)) {
          // Sort alphabetically
          dirFiles.sort((a, b) => a.name.localeCompare(b.name));
          setShuffledDirs((prev) => {
            const next = new Set(prev);
            next.delete(dirPath);
            return next;
          });
        } else {
          // Shuffle
          for (let i = dirFiles.length - 1; i > 0; i--) {
            const j = Math.floor(Math.random() * (i + 1));
            [dirFiles[i], dirFiles[j]] = [dirFiles[j], dirFiles[i]];
          }
          setShuffledDirs((prev) => new Set(prev).add(dirPath));
        }
      }

      // Flatten back to array while maintaining directory order
      return Object.values(filesByDir).flat();
    });
  }

  async function handleTransfer() {
    if (!destDir) {
      alert("Please select a destination directory");
      return;
    }
    try {
      if (splitDuringTransfer && keepChunks && !savePath) {
        alert("Choose where to save the split files");
        return;
      }
      if (splitDuringTransfer && !(await invoke<boolean>("check_ffmpeg"))) {
        alert("Install ffmpeg to split audio during transfer");
        return;
      }
      setStage(splitDuringTransfer ? "Preparing chunks" : "Copying");
      setProgress(0);
      setIsTransferring(true);
      const saved = await invoke<string | null>("copy_files", {
        files,
        destPath: destDir,
        mode: transferMode,
        splitOptions: splitDuringTransfer
          ? {
              minutes: chunkMinutes,
              cut_at_silence: cutAtSilence,
              save_path: keepChunks ? savePath : null,
            }
          : null,
      });
      alert(
        saved
          ? `Files transferred successfully! Split files saved in:\n${saved}`
          : "Files transferred successfully!",
      );
    } catch (error) {
      alert(`Transfer failed: ${error}`);
    } finally {
      setIsTransferring(false);
      setProgress(0);
      setCurrentFile("");

      // Refresh existing file count after transfer
      if (destDir) {
        try {
          const existingFiles = await invoke<AudioFile[]>("deep_list_files", {
            path: destDir,
          });
          setExistingFileCount(existingFiles.length);
        } catch (error) {
          console.error("Failed to list destination files:", error);
          setExistingFileCount(0);
        }
      }
    }
  }

  return (
    <div className="file-transfer-container">
      <div className="file-transfer-columns">
        <div className="column">
          <p>
            If you try to copy audio files to Shokz headphones with most tools,
            they'll end up out of order. Instead of sorting by filename, the
            headphones decide which track is next according to when each file
            was copied.
          </p>
          <p>
            This program copies the files one at a time, ensuring each has
            arrived before sending the next.
          </p>
        </div>
        <div className="column">
          <fieldset
            disabled={isTransferring}
            style={{ border: 0, padding: 0, minWidth: 0 }}
          >
            <ol className="controls">
              <li>
                Choose a folder on your computer with the audio files you want
                to transfer.
                <div className="controls-file-choice">
                  <FileChoice
                    label="Source Folder"
                    value={sourceDir}
                    onChange={async (path) => {
                      setSourceDir(path);
                      const audioFiles = await invoke<AudioFile[]>(
                        "list_audio_files",
                        {
                          path,
                        },
                      );
                      setFiles(audioFiles);
                    }}
                    storageKey="filetransfer_source_folder" // Add storageKey prop
                  />
                </div>
              </li>
              <li>
                Choose the folder for your headphones
                <div className="controls-file-choice">
                  <FileChoice
                    label="Destination Folder"
                    value={destDir}
                    onChange={async (path) => {
                      setDestDir(path);
                      if (path) {
                        try {
                          const existingFiles = await invoke<AudioFile[]>(
                            "deep_list_files",
                            {
                              path,
                            },
                          );
                          setExistingFileCount(existingFiles.length);
                        } catch (error) {
                          console.error(
                            "Failed to list destination files:",
                            error,
                          );
                          setExistingFileCount(0);
                        }
                      } else {
                        setExistingFileCount(0);
                      }
                    }}
                    storageKey="filetransfer_dest_folder" // Add storageKey prop
                  />
                </div>
              </li>
              <li>
                Choose whether to
                <div className="radio-group">
                  <div className="radio-option">
                    <input
                      type="radio"
                      id="append"
                      name="transferMode"
                      value="append"
                      checked={transferMode === "append"}
                      onChange={(e) =>
                        setTransferMode(e.target.value as "append" | "replace")
                      }
                    />
                    <label htmlFor="append">Add after existing files</label>
                  </div>
                  <div className="radio-option">
                    <input
                      type="radio"
                      id="replace"
                      name="transferMode"
                      value="replace"
                      checked={transferMode === "replace"}
                      onChange={(e) =>
                        setTransferMode(e.target.value as "append" | "replace")
                      }
                    />
                    <label htmlFor="replace">
                      Delete existing files first ({existingFileCount} file
                      {existingFileCount !== 1 ? "s" : ""} will be removed)
                    </label>
                  </div>
                </div>
              </li>
              <li>
                <label>
                  <input
                    type="checkbox"
                    checked={splitDuringTransfer}
                    onChange={(e) => setSplitDuringTransfer(e.target.checked)}
                  />{" "}
                  Split long tracks during transfer
                </label>
                {splitDuringTransfer && (
                  <div className="split-transfer-options">
                    <label>
                      Minutes per chunk:{" "}
                      <input
                        type="number"
                        min="1"
                        max="120"
                        value={chunkMinutes}
                        onChange={(e) =>
                          setChunkMinutes(
                            Math.min(
                              120,
                              Math.max(
                                1,
                                Math.floor(Number(e.target.value)) || 1,
                              ),
                            ),
                          )
                        }
                      />
                    </label>
                    <label>
                      <input
                        type="checkbox"
                        checked={cutAtSilence}
                        onChange={(e) => setCutAtSilence(e.target.checked)}
                      />{" "}
                      Prefer cuts at silence (chunk lengths may vary)
                    </label>
                    <label>
                      <input
                        type="checkbox"
                        checked={keepChunks}
                        onChange={(e) => setKeepChunks(e.target.checked)}
                      />{" "}
                      Keep split files on this computer
                    </label>
                    {keepChunks && (
                      <>
                        <FileChoice
                          label="Save split files to"
                          value={savePath}
                          onChange={setSavePath}
                          storageKey="filetransfer_split_save_folder"
                        />
                        <p>
                          A new book subfolder will be created here for each
                          transfer.
                        </p>
                      </>
                    )}
                    <p>
                      Original files stay unchanged. Chunks are prepared before
                      existing headset files are deleted.
                    </p>
                  </div>
                )}
              </li>
            </ol>
          </fieldset>
        </div>
        <div className="column">
          <div className="file-list">
            <h2>Files to Transfer:</h2>
            <ul className="directory-list">
              {Object.entries(
                files.reduce<DirectoryStructure>((acc, file) => {
                  const dir = file.relative_path || "";
                  if (!acc[dir]) acc[dir] = [];
                  acc[dir].push(file);
                  return acc;
                }, {}),
              ).map(([dir, dirFiles]) =>
                dir ? (
                  <li key={dir} className="top-of-map">
                    <div className="directory-header">
                      <div
                        className="directory-title"
                        onClick={() =>
                          setExpandedDirs((prev) => {
                            const next = new Set(prev);
                            if (next.has(dir)) {
                              next.delete(dir);
                            } else {
                              next.add(dir);
                            }
                            return next;
                          })
                        }
                      >
                        <span>
                          <span
                            className={`directory-toggle ${
                              expandedDirs.has(dir) ? "expanded" : ""
                            }`}
                          >
                            ▶
                          </span>
                          {dir}
                        </span>
                        <span className="directory-count">
                          {`${dirFiles.length} files`}
                        </span>
                      </div>
                      <button
                        className="shuffle-button"
                        onClick={(e) => {
                          e.stopPropagation();
                          toggleDirectoryOrder(dir);
                          setExpandedDirs((prev) => new Set(prev).add(dir));
                        }}
                      >
                        {shuffledDirs.has(dir) ? "↕️ Sort" : "🔀 Shuffle"}
                      </button>
                    </div>
                    {expandedDirs.has(dir) && (
                      <ul className="directory-files">
                        {dirFiles.map((file) => (
                          <li key={file.path}>{file.name}</li>
                        ))}
                      </ul>
                    )}
                  </li>
                ) : (
                  dirFiles.map((file) => <li key={file.path}>{file.name}</li>)
                ),
              )}
            </ul>
          </div>
        </div>
      </div>
      {isTransferring && (
        <div className="progress">
          <p>
            {stage}: {currentFile}
          </p>
          <p>Progress: {progress}%</p>
          <div className="progress-bar">
            <div
              className="progress-bar-fill"
              style={{ width: `${progress}%` }}
            />
          </div>
        </div>
      )}

      <button
        onClick={handleTransfer}
        disabled={!destDir || files.length === 0 || isTransferring}
        className="transfer-button"
      >
        {isTransferring ? "Transferring..." : "Transfer Files"}
      </button>
    </div>
  );
}

export default FileTransfer;
